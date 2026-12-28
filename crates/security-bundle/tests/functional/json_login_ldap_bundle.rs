//! `JsonLdapLoginBundle` (`Tests/Functional/Bundle/JsonLdapLoginBundle`):
//! the `TestController` the `JsonLoginLdap` test case routes to, the
//! `DummyRoleFetcher` of its `ldap` user provider, and
//! `JsonLoginLdapTest`'s stub and mocked LDAP adapters.
//!
//! Upstream: symfony/security-bundle Tests/Functional/Bundle/JsonLdapLoginBundle/Controller/TestController.php Tests/Functional/Bundle/JsonLdapLoginBundle/Security/Ldap/DummyRoleFetcher.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::services::ldap::{adapter_value, role_fetcher_value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as Classes};
use symfony_http_foundation::json_response::JsonResponse;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::program::Program;
use symfony_ldap::adapter::{
    AdapterInterface, CollectionInterface, CollectionRef, ConnectionInterface,
    EntryManagerInterface, QueryInterface, QueryRef, SaslBind,
};
use symfony_ldap::exception::Class as LdapClass;
use symfony_ldap::security::RoleFetcherInterface;
use symfony_ldap::{Entry, Error as LdapError};
use symfony_security_core::user::user_interface::user_of;

/// `TestController::class`.
const TEST_CONTROLLER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\JsonLdapLoginBundle\\Controller\\TestController";

/// `DummyRoleFetcher::class`.
const DUMMY_ROLE_FETCHER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\JsonLdapLoginBundle\\Security\\Ldap\\DummyRoleFetcher";

/// `Adapter::class`: the service id the stub adapter replaces.
pub const ADAPTER: &str = "Symfony\\Component\\Ldap\\Adapter\\ExtLdap\\Adapter";

/// `UserInterface::class`.
const USER_INTERFACE: &str = "Symfony\\Component\\Security\\Core\\User\\UserInterface";

/// The program `TestController` is: `loginCheckAction(UserInterface
/// $user)` answers `{"message": "Welcome @<user>!", "roles": [...]}`.
pub fn program() -> Program {
    let mut classes = ClassRegistry::new();
    let name = format!("{TEST_CONTROLLER}::loginCheckAction");
    let message = format!("Non-static method {name}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&name)
    .with_parameters(vec![Parameter::new("user").typed(USER_INTERFACE)]);
    let method = Method::new("loginCheckAction", unbound).with_this(|_, arguments| {
        let user = arguments.first().and_then(user_of);
        let identifier = user
            .as_ref()
            .map_or_default(|user| user.get_user_identifier());
        let roles: PhpArray = user
            .map_or_default(|user| user.get_roles())
            .into_iter()
            .enumerate()
            .map(|(i, role)| (i64::try_from(i).unwrap_or_default(), Value::from(role)))
            .collect();
        let response = JsonResponse::new(
            Value::Array(php_array![
                "message" => format!("Welcome @{identifier}!"),
                "roles" => Value::Array(roles),
            ]),
            200,
            Vec::<(&str, &str)>::new(),
            false,
        )
        .map(Response::from)
        .map_err(|e| Arc::new(e) as Throwable)?;
        Ok(ControllerResult::Response(Handle::new(response)))
    });
    if let Err(error) = classes.declare_class(Class::new(TEST_CONTROLLER).with_method(method)) {
        panic!("TestController: {error:?}");
    }
    Program::new(classes, Registry::default())
}

/// `class DummyRoleFetcher implements RoleFetcherInterface`.
#[derive(Debug)]
struct DummyRoleFetcher;

impl RoleFetcherInterface for DummyRoleFetcher {
    fn fetch_roles(&self, entry: &Entry) -> Vec<String> {
        let spomky = entry
            .get_attribute("uid", true)
            .is_some_and(|values| values.len() == 1 && values[0] == "spomky");
        if spomky {
            return vec!["ROLE_SUPER_ADMIN".to_owned(), "ROLE_USER".to_owned()];
        }
        vec!["ROLE_LDAP_USER_42".to_owned(), "ROLE_USER".to_owned()]
    }
}

/// Declares the constructors of the bundle's services.
pub fn register_services(registry: &mut Classes) {
    registry.add_class(
        ClassMetadata::class(DUMMY_ROLE_FETCHER).with_constructor(|_| {
            Ok(role_fetcher_value(
                DUMMY_ROLE_FETCHER,
                Arc::new(DummyRoleFetcher),
            ))
        }),
    );
}

/// `createStub(ConnectionInterface::class)`: `false`, nothing and `''`.
#[derive(Debug)]
struct StubConnection;

impl ConnectionInterface for StubConnection {
    fn is_bound(&self) -> bool {
        false
    }

    fn bind(&self, _dn: Option<&str>, _password: Option<&str>) -> Result<(), LdapError> {
        Ok(())
    }

    fn sasl_bind(&self, _sasl: &SaslBind<'_>) -> Result<(), LdapError> {
        Ok(())
    }

    fn whoami(&self) -> Result<String, LdapError> {
        Ok(String::new())
    }
}

/// The test's `ArrayObject` collection of one entry.
#[derive(Debug)]
struct ArrayCollection(Vec<Entry>);

impl CollectionInterface for ArrayCollection {
    fn to_array(&self) -> Result<Vec<Entry>, LdapError> {
        Ok(self.0.clone())
    }

    fn count(&self) -> Result<usize, LdapError> {
        Ok(self.0.len())
    }
}

/// The stub query: `execute()` gives the collection.
#[derive(Debug)]
struct StubQuery(CollectionRef);

impl QueryInterface for StubQuery {
    fn execute(&self) -> Result<CollectionRef, LdapError> {
        Ok(Arc::clone(&self.0))
    }
}

/// The stub adapter: its connection and query; `escape()` gives `''`.
#[derive(Debug)]
struct StubAdapter {
    connection: Arc<StubConnection>,
    query: QueryRef,
}

impl AdapterInterface for StubAdapter {
    fn get_connection(&self) -> Result<Arc<dyn ConnectionInterface>, LdapError> {
        Ok(Arc::clone(&self.connection) as Arc<dyn ConnectionInterface>)
    }

    fn create_query(
        &self,
        _dn: &str,
        _query: &str,
        _options: &PhpArray,
    ) -> Result<QueryRef, LdapError> {
        Ok(Arc::clone(&self.query))
    }

    fn get_entry_manager(&self) -> Result<Arc<dyn EntryManagerInterface>, LdapError> {
        Err(LdapError::new(LdapClass::Ldap, "not stubbed"))
    }

    fn escape(&self, _subject: &str, _ignore: &str, _flags: i64) -> String {
        String::new()
    }
}

/// `testDefaultJsonLdapLoginSuccess()`'s stub adapter, whose query finds
/// `new Entry('', ['uid' => ['spomky']])`.
pub fn ldap_stub() -> Value {
    let entry = Entry::new("", [("uid", vec!["spomky"])]);
    let collection: CollectionRef = Arc::new(ArrayCollection(vec![entry]));
    adapter_value(
        "Symfony\\Component\\Ldap\\Adapter\\AdapterInterface@anonymous",
        Arc::new(StubAdapter {
            connection: Arc::new(StubConnection),
            query: Arc::new(StubQuery(collection)),
        }),
    )
}

/// The identifiers whose password a [`mock_ldap_adapter`] checked.
pub type CheckedIdentifiers = Arc<Mutex<Vec<String>>>;

/// `mockLdapAdapter()`'s connection: `bind()` of a user's DN notes the
/// user and accepts only `spomky`'s password.
#[derive(Debug)]
struct MockConnection(CheckedIdentifiers);

impl ConnectionInterface for MockConnection {
    fn is_bound(&self) -> bool {
        true
    }

    fn bind(&self, dn: Option<&str>, password: Option<&str>) -> Result<(), LdapError> {
        let user = dn
            .and_then(|dn| dn.strip_prefix("uid="))
            .and_then(|dn| dn.split_once(','))
            .map(|(user, _)| user);
        let Some(user) = user else {
            return Ok(());
        };
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(user.to_owned());
        if user != "spomky" || password != Some("ldap-pass") {
            return Err(LdapError::new(LdapClass::InvalidCredentials, ""));
        }
        Ok(())
    }

    fn sasl_bind(&self, _sasl: &SaslBind<'_>) -> Result<(), LdapError> {
        Ok(())
    }

    fn whoami(&self) -> Result<String, LdapError> {
        Ok(String::new())
    }
}

/// `mockLdapAdapter()`'s adapter: a directory of `spomky` alone, whose
/// `escape()` gives the subject back.
#[derive(Debug)]
struct MockAdapter(Arc<MockConnection>);

impl AdapterInterface for MockAdapter {
    fn get_connection(&self) -> Result<Arc<dyn ConnectionInterface>, LdapError> {
        Ok(Arc::clone(&self.0) as Arc<dyn ConnectionInterface>)
    }

    fn create_query(
        &self,
        _dn: &str,
        query: &str,
        _options: &PhpArray,
    ) -> Result<QueryRef, LdapError> {
        let entries = if query.contains("spomky") {
            vec![Entry::new(
                "uid=spomky,dc=onfroy,dc=net",
                [("uid", vec!["spomky"])],
            )]
        } else {
            Vec::new()
        };
        Ok(Arc::new(StubQuery(Arc::new(ArrayCollection(entries)))))
    }

    fn get_entry_manager(&self) -> Result<Arc<dyn EntryManagerInterface>, LdapError> {
        Err(LdapError::new(LdapClass::Ldap, "not stubbed"))
    }

    fn escape(&self, subject: &str, _ignore: &str, _flags: i64) -> String {
        subject.to_owned()
    }
}

/// `mockLdapAdapter($client)`'s adapter, which notes in `checked` the
/// identifiers whose password was checked against the directory.
pub fn mock_ldap_adapter(checked: CheckedIdentifiers) -> Value {
    adapter_value(
        "Symfony\\Component\\Ldap\\Adapter\\AdapterInterface@anonymous",
        Arc::new(MockAdapter(Arc::new(MockConnection(checked)))),
    )
}
