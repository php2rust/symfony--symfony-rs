//! The constructors of the session services of `FrameworkBundle`
//! (`Resources/config/session.php`): `session.factory` (a
//! `SessionFactory` whose usage reporter is a `[$object, 'method']`
//! callable), the `session.storage.factory.mock_file` storage factory and
//! its inline `MetadataBag`, and the session handlers: `SessionHandler`,
//! `NativeFileSessionHandler`, `StrictSessionHandler`,
//! `SessionHandlerFactory::createHandler()` (`session.abstract_handler`)
//! and, with the feature `pdo`, `PdoSessionHandler`. Not upstream's.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{Key, Object, PhpArray, PhpObject, PhpString, Value};
use symfony_cache::dependency_injection::redis_services::RedisConnectionObject;
use symfony_cache::session::session_handler_factory::Connection;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_http_foundation::php_session::SessionHandler;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_foundation::session::UsageReporter;
use symfony_http_foundation::session::session_factory::SessionFactory;
use symfony_http_foundation::session::storage::handler::native_file_session_handler::{
    self, NativeFileSessionHandler,
};
#[cfg(feature = "pdo")]
use symfony_http_foundation::session::storage::handler::pdo_session_handler;
use symfony_http_foundation::session::storage::handler::strict_session_handler::{
    self, StrictSessionHandler,
};
use symfony_http_foundation::session::storage::handler::{session_handler_factory, thrown};
use symfony_http_foundation::session::storage::metadata_bag::MetadataBag;
use symfony_http_foundation::session::storage::mock_file_session_storage_factory::MockFileSessionStorageFactory;
use symfony_http_foundation::session::storage::session_storage_factory_interface::SessionStorageFactoryInterface;
use symfony_http_foundation::session_object::{
    SESSION_FACTORY, SessionFactoryObject, SessionHandlerObject,
};
use symfony_http_kernel::exception::Throwable;

/// `Symfony\Component\HttpFoundation\Session\Storage\MetadataBag`.
pub const METADATA_BAG: &str = "Symfony\\Component\\HttpFoundation\\Session\\Storage\\MetadataBag";

/// `Symfony\Component\HttpFoundation\Session\Storage\MockFileSessionStorageFactory`.
pub const MOCK_FILE_SESSION_STORAGE_FACTORY: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\MockFileSessionStorageFactory";

/// `Symfony\Component\HttpFoundation\Session\Storage\SessionStorageFactoryInterface`.
pub const SESSION_STORAGE_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\SessionStorageFactoryInterface";

/// `Symfony\Component\HttpFoundation\Session\SessionBagInterface`.
const SESSION_BAG_INTERFACE: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\SessionBagInterface";

/// A Rust value as a PHP object of `class` (with no methods), which
/// Rust code reads back with [`Wrapped::of`].
struct Wrapped<T: ?Sized> {
    class: &'static str,
    interfaces: &'static [&'static str],
    inner: Arc<T>,
}

impl<T: ?Sized> std::fmt::Debug for Wrapped<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Wrapped")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl<T: ?Sized + Send + Sync + 'static> Wrapped<T> {
    fn value(class: &'static str, interfaces: &'static [&'static str], inner: Arc<T>) -> Value {
        Value::Object(Arc::new(Self {
            class,
            interfaces,
            inner,
        }))
    }

    fn of(value: &Value) -> Option<Arc<T>> {
        let Value::Object(object) = value else {
            return None;
        };
        let any: Arc<dyn std::any::Any + Send + Sync> = Object::clone(object);
        any.downcast::<Self>()
            .ok()
            .map(|wrapped| Arc::clone(&wrapped.inner))
    }
}

impl<T: ?Sized + Send + Sync + 'static> PhpObject for Wrapped<T> {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(self.class)
            || self
                .interfaces
                .iter()
                .any(|interface| class.eq_ignore_ascii_case(interface))
    }
}

fn add(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: impl Fn(&PhpArray) -> symfony_dependency_injection::Result<Value>
    + Send
    + Sync
    + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

/// A `callable` argument that PHP would call with no arguments: a
/// `[$object, 'method']` pair (its errors are dropped, as the usage
/// reporter returns nothing).
fn usage_reporter(callable: &Value) -> Option<UsageReporter> {
    let pair = callable.as_array()?;
    let object = pair.get(&Key::Int(0))?.clone();
    let method = pair.get(&Key::Int(1))?.to_php_string()?;
    let method = method.to_string_lossy().into_owned();
    let Value::Object(object) = object else {
        return None;
    };
    Some(Arc::new(move || {
        let _ = object.call_method(&method, &[]);
    }))
}

/// What a session handler or its factory throws as the container's error.
fn handler_error(e: &Throwable) -> Error {
    if let Some(e) = symfony_cache::exception::Exception::of(&**e) {
        return Error::new(ErrorKind::Other(e.class().to_owned()), e.message.clone());
    }
    let e = thrown(e);
    Error::new(
        ErrorKind::Other(e.class.clone()),
        e.message.to_string_lossy().into_owned(),
    )
}

/// `SessionHandlerFactory::createHandler(object|string $connection, array
/// $options = [])`: a DSN, or the Redis connection of a
/// `.cache_connection.*` service.
fn create_handler(arguments: &PhpArray) -> Result<Value, Error> {
    let connection = argument(arguments, 0, "connection");
    let options = match argument(arguments, 1, "options") {
        Value::Array(options) => options,
        _ => PhpArray::new(),
    };
    let redis = connection
        .as_object()
        .and_then(|object| object.downcast_ref::<RedisConnectionObject>());
    let connection = if let Some(redis) = redis {
        Connection::Redis(redis.0.clone())
    } else if connection.as_object().is_some() {
        Connection::Other(session_handler_factory::Connection::Object(
            connection.debug_type(),
        ))
    } else {
        let dsn = connection.to_php_string().unwrap_or_default();
        Connection::Other(session_handler_factory::Connection::Dsn(
            dsn.to_string_lossy().into_owned(),
        ))
    };
    symfony_cache::session::session_handler_factory::create_handler(connection, &options, None)
        .map(|handler| SessionHandlerObject::value(handler.into_dyn()))
        .map_err(|e| handler_error(&e))
}

/// `new PdoSessionHandler(\PDO|string|null $pdoOrDsn = null, array
/// $options = [])`: a DSN or `null` (a `\PDO` is no container value here).
#[cfg(feature = "pdo")]
fn new_pdo_session_handler(arguments: &PhpArray) -> Result<Value, Error> {
    use pdo_session_handler::{Options, PdoOrDsn, PdoSessionHandler};

    let pdo_or_dsn = match argument(arguments, 0, "pdoOrDsn") {
        Value::Null => PdoOrDsn::SavePath,
        Value::String(dsn) => PdoOrDsn::Dsn(dsn.to_string_lossy().into_owned()),
        value => {
            return Err(Error::new(
                ErrorKind::Other("TypeError".to_owned()),
                format!(
                    "{}::__construct(): Argument #1 ($pdoOrDsn) must be of type PDO|string|null, {} given",
                    pdo_session_handler::CLASS,
                    value.debug_type()
                ),
            ));
        }
    };
    let options = match argument(arguments, 1, "options") {
        Value::Array(options) => Options::from_array(&options),
        _ => Options::default(),
    };
    PdoSessionHandler::new(pdo_or_dsn, options)
        .map(|handler| SessionHandlerObject::value(Arc::new(handler)))
        .map_err(|e| handler_error(&e))
}

/// Declares to `registry` the session handlers.
fn register_handlers(registry: &mut ClassRegistry) {
    add(registry, "SessionHandler", |_| {
        Ok(SessionHandlerObject::value(Arc::new(SessionHandler)))
    });
    add(registry, native_file_session_handler::CLASS, |arguments| {
        let save_path = argument(arguments, 0, "savePath");
        let save_path =
            (!save_path.is_null()).then(|| save_path.to_php_string().unwrap_or_default());
        NativeFileSessionHandler::new(save_path.as_ref().map(PhpString::as_bytes))
            .map(|handler| SessionHandlerObject::value(Arc::new(handler)))
            .map_err(|e| handler_error(&(Arc::new(e) as Throwable)))
    });
    add(registry, strict_session_handler::CLASS, |arguments| {
        let handler = argument(arguments, 0, "handler");
        let handler = SessionHandlerObject::handler(&handler).ok_or_else(|| {
            Error::new(
                ErrorKind::Other("TypeError".to_owned()),
                format!(
                    "{}::__construct(): Argument #1 ($handler) must be of type SessionHandlerInterface, {} given",
                    strict_session_handler::CLASS,
                    handler.debug_type()
                ),
            )
        })?;
        StrictSessionHandler::new(handler)
            .map(|handler| SessionHandlerObject::value(Arc::new(handler)))
            .map_err(|e| handler_error(&(Arc::new(e) as Throwable)))
    });
    #[cfg(feature = "pdo")]
    add(
        registry,
        pdo_session_handler::CLASS,
        new_pdo_session_handler,
    );

    let mut factory = registry.class(session_handler_factory::CLASS).map_or_else(
        || ClassMetadata::class(session_handler_factory::CLASS),
        |c| (*c).clone(),
    );
    factory
        .methods
        .retain(|method| !method.name.eq_ignore_ascii_case("createHandler"));
    registry.add_class(
        factory.with_method(
            MethodMetadata::public("createHandler")
                .with_static(true)
                .with_return_type(
                    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\AbstractSessionHandler",
                )
                .with_implementation(create_handler),
        ),
    );
}

/// Declares to `registry` the constructors of `SessionFactory`,
/// `MockFileSessionStorageFactory`, `MetadataBag` and the session
/// handlers.
pub fn register_classes(registry: &mut ClassRegistry) {
    register_handlers(registry);
    add(registry, METADATA_BAG, |arguments| {
        let storage_key = argument(arguments, 0, "storageKey")
            .to_php_string()
            .map_or_else(
                || "_sf2_meta".to_owned(),
                |s| s.to_string_lossy().into_owned(),
            );
        let threshold = php_value::ops::to_int(&argument(arguments, 1, "updateThreshold"));
        let lifetime = argument(arguments, 2, "cookieLifetime");
        let lifetime = (!lifetime.is_null()).then(|| php_value::ops::to_int(&lifetime));
        Ok(Wrapped::value(
            METADATA_BAG,
            &[SESSION_BAG_INTERFACE],
            Arc::new(MetadataBag::new(storage_key, threshold, lifetime)),
        ))
    });
    add(registry, MOCK_FILE_SESSION_STORAGE_FACTORY, |arguments| {
        let save_path = argument(arguments, 0, "savePath")
            .to_php_string()
            .map(|s| s.as_bytes().to_vec());
        let name = argument(arguments, 1, "name").to_php_string().map_or_else(
            || "MOCKSESSID".to_owned(),
            |s| s.to_string_lossy().into_owned(),
        );
        let meta_bag = argument(arguments, 2, "metaBag");
        let meta_bag = if meta_bag.is_null() {
            None
        } else {
            Some(Wrapped::<MetadataBag>::of(&meta_bag).ok_or_else(|| {
                Error::new(
                    ErrorKind::Other("TypeError".to_owned()),
                    format!(
                        "{MOCK_FILE_SESSION_STORAGE_FACTORY}::__construct(): Argument #3 ($metaBag) must be of type ?{METADATA_BAG}"
                    ),
                )
            })?)
        };
        let factory: Arc<dyn SessionStorageFactoryInterface> = Arc::new(
            MockFileSessionStorageFactory::new(save_path, name, meta_bag),
        );
        Ok(Wrapped::value(
            MOCK_FILE_SESSION_STORAGE_FACTORY,
            &[SESSION_STORAGE_FACTORY_INTERFACE],
            factory,
        ))
    });
    add(registry, SESSION_FACTORY, |arguments| {
        let stack =
            RequestStackObject::stack(&argument(arguments, 0, "requestStack")).unwrap_or_default();
        let storage_factory =
            Wrapped::<dyn SessionStorageFactoryInterface>::of(&argument(
                arguments,
                1,
                "storageFactory",
            ))
            .ok_or_else(|| {
                Error::new(
                    ErrorKind::Other("TypeError".to_owned()),
                    format!(
                        "{SESSION_FACTORY}::__construct(): Argument #2 ($storageFactory) must be of type {SESSION_STORAGE_FACTORY_INTERFACE}"
                    ),
                )
            })?;
        let reporter = usage_reporter(&argument(arguments, 2, "usageReporter"));
        Ok(SessionFactoryObject::value(
            SESSION_FACTORY,
            Arc::new(SessionFactory::new(stack, storage_factory, reporter)),
        ))
    });
}
