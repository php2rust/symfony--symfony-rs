//! Mocks of the interfaces (PHPUnit's `createMock()`), and the LDAP
//! server of the integration tests (`LdapTestCase::getLdapConfig()`).
//!
//! Upstream: none

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_ldap::adapter::connection_interface::SaslBind;
use php2rs_rustfony_ldap::adapter::{
    AdapterInterface, CollectionInterface, CollectionRef, ConnectionInterface,
    EntryManagerInterface, QueryInterface, QueryRef,
};
use php2rs_rustfony_ldap::php_ldap::Link;
use php2rs_rustfony_ldap::{Entry, Error, LdapInterface};

/// A lock of a mutex, poisoned or not.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub type BindFn = Box<dyn Fn(Option<&str>, Option<&str>) -> Result<(), Error> + Send + Sync>;
type EscapeFn = Box<dyn Fn(&str, &str, i64) -> String + Send + Sync>;

/// A mock connection: records its binds.
#[derive(Debug, Default)]
pub struct MockConnection {
    pub binds: Mutex<Vec<(Option<String>, Option<String>)>>,
}

impl ConnectionInterface for MockConnection {
    fn is_bound(&self) -> bool {
        false
    }

    fn bind(&self, dn: Option<&str>, password: Option<&str>) -> Result<(), Error> {
        lock(&self.binds).push((dn.map(str::to_owned), password.map(str::to_owned)));
        Ok(())
    }

    fn sasl_bind(&self, _sasl: &SaslBind<'_>) -> Result<(), Error> {
        Ok(())
    }

    fn whoami(&self) -> Result<String, Error> {
        Ok(String::new())
    }
}

/// A query stub: `execute()` gives its collection.
#[derive(Debug)]
pub struct MockQuery {
    pub collection: CollectionRef,
    pub executed: Mutex<usize>,
}

impl MockQuery {
    pub fn new(collection: CollectionRef) -> Arc<Self> {
        Arc::new(Self {
            collection,
            executed: Mutex::new(0),
        })
    }
}

impl QueryInterface for MockQuery {
    fn execute(&self) -> Result<CollectionRef, Error> {
        *lock(&self.executed) += 1;
        Ok(Arc::clone(&self.collection))
    }
}

/// A collection mock: a count and the entries `offsetGet()` gives.
#[derive(Debug, Default)]
pub struct MockCollection {
    pub count: usize,
    pub entries: Vec<Entry>,
    pub count_calls: Mutex<usize>,
    pub offset_get_calls: Mutex<Vec<usize>>,
}

impl MockCollection {
    pub fn new(count: usize, entries: Vec<Entry>) -> Arc<Self> {
        Arc::new(Self {
            count,
            entries,
            ..Self::default()
        })
    }
}

impl CollectionInterface for MockCollection {
    fn to_array(&self) -> Result<Vec<Entry>, Error> {
        Ok(self.entries.clone())
    }

    fn count(&self) -> Result<usize, Error> {
        *lock(&self.count_calls) += 1;
        Ok(self.count)
    }

    fn offset_get(&self, offset: usize) -> Result<Option<Entry>, Error> {
        lock(&self.offset_get_calls).push(offset);
        Ok(self.entries.get(offset).cloned())
    }
}

/// An `LdapInterface` mock.
pub struct MockLdap {
    pub bind: BindFn,
    pub escape: EscapeFn,
    pub query: Option<QueryRef>,
    pub binds: Mutex<Vec<(Option<String>, Option<String>)>>,
    pub escapes: Mutex<Vec<(String, String, i64)>>,
    pub queries: Mutex<Vec<(String, String, PhpArray)>>,
}

impl std::fmt::Debug for MockLdap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MockLdap")
    }
}

impl Default for MockLdap {
    fn default() -> Self {
        Self {
            bind: Box::new(|_, _| Ok(())),
            escape: Box::new(|_, _, _| String::new()),
            query: None,
            binds: Mutex::default(),
            escapes: Mutex::default(),
            queries: Mutex::default(),
        }
    }
}

impl MockLdap {
    /// `->method('escape')->willReturnArgument(0)`.
    pub fn escape_argument(mut self) -> Self {
        self.escape = Box::new(|subject, _, _| subject.to_owned());
        self
    }

    /// `->method('escape')->willReturn($value)`.
    pub fn escape_returns(mut self, value: &'static str) -> Self {
        self.escape = Box::new(move |_, _, _| value.to_owned());
        self
    }

    /// `->method('query')->willReturn($query)`.
    pub fn query_returns(mut self, query: QueryRef) -> Self {
        self.query = Some(query);
        self
    }

    pub fn bind_calls(&self) -> usize {
        lock(&self.binds).len()
    }
}

impl LdapInterface for MockLdap {
    fn bind(&self, dn: Option<&str>, password: Option<&str>) -> Result<(), Error> {
        lock(&self.binds).push((dn.map(str::to_owned), password.map(str::to_owned)));
        (self.bind)(dn, password)
    }

    fn sasl_bind(&self, _sasl: &SaslBind<'_>) -> Result<(), Error> {
        Ok(())
    }

    fn whoami(&self) -> Result<String, Error> {
        Ok(String::new())
    }

    fn query(&self, dn: &str, query: &str, options: &PhpArray) -> Result<QueryRef, Error> {
        lock(&self.queries).push((dn.to_owned(), query.to_owned(), options.clone()));
        // A stub returns a stub query: an empty collection.
        Ok(self
            .query
            .clone()
            .unwrap_or_else(|| MockQuery::new(MockCollection::new(0, Vec::new())) as QueryRef))
    }

    fn get_entry_manager(&self) -> Result<Arc<dyn EntryManagerInterface>, Error> {
        unreachable!("not expected")
    }

    fn escape(&self, subject: &str, ignore: &str, flags: i64) -> String {
        lock(&self.escapes).push((subject.to_owned(), ignore.to_owned(), flags));
        (self.escape)(subject, ignore, flags)
    }
}

/// An `AdapterInterface` mock.
#[derive(Debug, Default)]
pub struct MockAdapter {
    pub connection: Option<Arc<MockConnection>>,
    pub get_connection_calls: Mutex<usize>,
    pub escapes: Mutex<Vec<(String, String, i64)>>,
    pub queries: Mutex<Vec<(String, String, PhpArray)>>,
}

impl AdapterInterface for MockAdapter {
    fn get_connection(&self) -> Result<Arc<dyn ConnectionInterface>, Error> {
        *lock(&self.get_connection_calls) += 1;
        Ok(Arc::clone(self.connection.as_ref().expect("a connection"))
            as Arc<dyn ConnectionInterface>)
    }

    fn create_query(&self, dn: &str, query: &str, options: &PhpArray) -> Result<QueryRef, Error> {
        lock(&self.queries).push((dn.to_owned(), query.to_owned(), options.clone()));
        Ok(MockQuery::new(MockCollection::new(0, Vec::new())) as QueryRef)
    }

    fn get_entry_manager(&self) -> Result<Arc<dyn EntryManagerInterface>, Error> {
        unreachable!("not expected")
    }

    fn escape(&self, subject: &str, ignore: &str, flags: i64) -> String {
        lock(&self.escapes).push((subject.to_owned(), ignore.to_owned(), flags));
        String::new()
    }
}

/// A PHP list of strings.
pub fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|v| Value::from(*v))))
}

/// A PHP array with these string keys.
pub fn array(pairs: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(*key, value.clone());
    }
    array
}

static SERVER: Mutex<()> = Mutex::new(());

/// The integration tests change the shared directory: one at a time.
pub fn server_lock() -> MutexGuard<'static, ()> {
    lock(&SERVER)
}

/// `getLdapConfig()`: `host` and `port` from `LDAP_HOST` and
/// `LDAP_PORT`, or `None` (the test is skipped, with a note) when no
/// server answers an anonymous bind there.
pub fn ldap_config(test: &str) -> Option<PhpArray> {
    let host = std::env::var("LDAP_HOST").unwrap_or_default();
    let port = std::env::var("LDAP_PORT").unwrap_or_default();
    let listening = Link::connect(&format!("ldap://{host}:{port}")).is_some_and(|mut link| {
        link.set_option(
            php2rs_rustfony_ldap::php_ldap::OPT_PROTOCOL_VERSION,
            Value::Int(3),
        ) && link.bind(None, None)
    });
    if !listening || host.is_empty() {
        eprintln!("{test}: skipped: No server is listening on LDAP_HOST:LDAP_PORT");
        return None;
    }
    Some(array(&[
        ("host", Value::from(host.as_str())),
        ("port", Value::from(port.as_str())),
    ]))
}
