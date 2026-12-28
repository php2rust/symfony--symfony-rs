//! Port of Symfony\Component\Ldap\Tests\LdapTest.php.
//!
//! Upstream: symfony/ldap Tests/LdapTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_ldap::adapter::{
    AdapterInterface, ConnectionInterface, EntryManagerInterface, QueryRef,
};
use php2rs_rustfony_ldap::exception::Class;
use php2rs_rustfony_ldap::{Error, Ldap, LdapInterface};

use crate::support::{MockAdapter, MockConnection, lock};

#[test]
fn testLdapBind() {
    let connection = Arc::new(MockConnection::default());
    let adapter = Arc::new(MockAdapter {
        connection: Some(Arc::clone(&connection)),
        ..MockAdapter::default()
    });
    let ldap = Ldap::new(Arc::clone(&adapter) as Arc<dyn AdapterInterface>);
    ldap.bind(Some("foo"), Some("bar")).unwrap();
    assert_eq!(1, *lock(&adapter.get_connection_calls));
    assert_eq!(
        vec![(Some("foo".to_owned()), Some("bar".to_owned()))],
        *lock(&connection.binds)
    );
}

#[test]
fn testLdapEscape() {
    let adapter = Arc::new(MockAdapter::default());
    let ldap = Ldap::new(Arc::clone(&adapter) as Arc<dyn AdapterInterface>);
    ldap.escape("foo", "bar", 0);
    assert_eq!(
        vec![("foo".to_owned(), "bar".to_owned(), 0)],
        *lock(&adapter.escapes)
    );
}

#[test]
fn testLdapQuery() {
    let adapter = Arc::new(MockAdapter::default());
    let ldap = Ldap::new(Arc::clone(&adapter) as Arc<dyn AdapterInterface>);
    let options = PhpArray::list([Value::from("baz")]);
    ldap.query("foo", "bar", &options).unwrap();
    assert_eq!(
        vec![("foo".to_owned(), "bar".to_owned(), options)],
        *lock(&adapter.queries)
    );
}

#[test]
fn testLdapCreate() {
    let ldap = Ldap::create("ext_ldap", PhpArray::new());
    assert!(ldap.is_ok());
}

#[test]
fn testCreateWithInvalidAdapterName() {
    let error = Ldap::create("foo", PhpArray::new()).unwrap_err();
    assert_eq!(Class::DriverNotFound, error.class);
}

/// The anonymous adapter of the test: records `reset()`.
#[derive(Debug, Default)]
struct ResettableAdapter {
    reset_called: AtomicBool,
}

impl AdapterInterface for ResettableAdapter {
    fn get_connection(&self) -> Result<Arc<dyn ConnectionInterface>, Error> {
        Err(Error::php("BadMethodCallException", &[], ""))
    }

    fn create_query(
        &self,
        _dn: &str,
        _query: &str,
        _options: &PhpArray,
    ) -> Result<QueryRef, Error> {
        Err(Error::php("BadMethodCallException", &[], ""))
    }

    fn get_entry_manager(&self) -> Result<Arc<dyn EntryManagerInterface>, Error> {
        Err(Error::php("BadMethodCallException", &[], ""))
    }

    fn escape(&self, _subject: &str, _ignore: &str, _flags: i64) -> String {
        unreachable!("BadMethodCallException")
    }

    fn reset(&self) {
        self.reset_called.store(true, Ordering::SeqCst);
    }
}

#[test]
fn testResetDelegatesToAdapter() {
    let adapter = Arc::new(ResettableAdapter::default());
    let ldap = Ldap::new(Arc::clone(&adapter) as Arc<dyn AdapterInterface>);
    ldap.reset();
    assert!(adapter.reset_called.load(Ordering::SeqCst));
}

#[test]
fn testResetWithAdapterWithoutResetMethod() {
    let adapter = Arc::new(MockAdapter::default());
    let ldap = Ldap::new(adapter as Arc<dyn AdapterInterface>);
    ldap.reset();
}
