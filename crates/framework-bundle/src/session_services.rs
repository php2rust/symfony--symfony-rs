//! The constructors of the session services of `FrameworkBundle`
//! (`Resources/config/session.php`): `session.factory` (a
//! `SessionFactory` whose usage reporter is a `[$object, 'method']`
//! callable), the `session.storage.factory.*` storage factories and their
//! inline `MetadataBag`, and the session handlers: `SessionHandler`,
//! `NativeFileSessionHandler`, `StrictSessionHandler`,
//! `SessionHandlerFactory::createHandler()` (`session.abstract_handler`)
//! and, with the feature `pdo`, `PdoSessionHandler`. Not upstream's.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{Key, Object, PhpArray, PhpObject, PhpString, Value};
use symfony_cache::dependency_injection::redis_services::RedisConnectionObject;
use symfony_cache::marshaller::MarshallerObject;
use symfony_cache::session::session_handler_factory::Connection;
use symfony_clock::PsrClockInterface;
use symfony_dependency_injection::bundle_support::service::{Service, add_class, typed_argument};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::exception::{Error, ErrorKind, to_thrown};
use symfony_http_foundation::exception as foundation;
use symfony_http_foundation::php_session::SessionHandler;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_foundation::session::UsageReporter;
use symfony_http_foundation::session::attribute::attribute_bag::AttributeBag;
use symfony_http_foundation::session::attribute::attribute_bag_interface::AttributeBagInterface;
use symfony_http_foundation::session::session_factory::{AttributeBagFactory, SessionFactory};
use symfony_http_foundation::session::storage::handler::HandlerResult;
use symfony_http_foundation::session::storage::handler::identity_marshaller::{
    self, IdentityMarshaller,
};
use symfony_http_foundation::session::storage::handler::marshaller_interface::MarshallerInterface;
use symfony_http_foundation::session::storage::handler::marshalling_session_handler::{
    self, MarshallingSessionHandler,
};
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
use symfony_http_foundation::session::storage::native_session_storage::SaveHandler;
use symfony_http_foundation::session::storage::native_session_storage_factory::NativeSessionStorageFactory;
use symfony_http_foundation::session::storage::php_bridge_session_storage_factory::PhpBridgeSessionStorageFactory;
use symfony_http_foundation::session::storage::session_storage_factory_interface::SessionStorageFactoryInterface;
use symfony_http_foundation::session_object::{
    SESSION_FACTORY, SessionFactoryObject, SessionHandlerObject,
};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::services::ValueClock;

/// `Symfony\Component\HttpFoundation\Session\Storage\MetadataBag`.
pub const METADATA_BAG: &str = "Symfony\\Component\\HttpFoundation\\Session\\Storage\\MetadataBag";

/// `Symfony\Component\HttpFoundation\Session\Storage\MockFileSessionStorageFactory`.
pub const MOCK_FILE_SESSION_STORAGE_FACTORY: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\MockFileSessionStorageFactory";

/// `Symfony\Component\HttpFoundation\Session\Storage\NativeSessionStorageFactory`.
pub const NATIVE_SESSION_STORAGE_FACTORY: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\NativeSessionStorageFactory";

/// `Symfony\Component\HttpFoundation\Session\Storage\PhpBridgeSessionStorageFactory`.
pub const PHP_BRIDGE_SESSION_STORAGE_FACTORY: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\PhpBridgeSessionStorageFactory";

/// `Symfony\Component\HttpFoundation\Session\Storage\SessionStorageFactoryInterface`.
pub const SESSION_STORAGE_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\SessionStorageFactoryInterface";

/// `Symfony\Component\HttpFoundation\Session\Attribute\AttributeBag`.
pub const ATTRIBUTE_BAG: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Attribute\\AttributeBag";

/// `Symfony\Component\HttpFoundation\Session\Attribute\AttributeBagInterface`.
const ATTRIBUTE_BAG_INTERFACE: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Attribute\\AttributeBagInterface";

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

/// A string argument; `None` when it is missing or `null`, whose text is
/// the empty string.
fn string_argument(arguments: &PhpArray, position: i64, name: &str) -> Option<PhpString> {
    match argument(arguments, position, name) {
        Value::Null => None,
        value => value.to_php_string(),
    }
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

/// The `?\Closure $attributeBagFactory` argument: a closure that gives a new
/// `session.attribute_bag`.
fn attribute_bag_factory(closure: &Value) -> Option<AttributeBagFactory> {
    let closure = closure.as_object()?.downcast_ref::<Closure>()?.clone();
    Some(Arc::new(move || {
        let bag = closure
            .invoke(&[])
            .map_err(|e| foundation::Error::from_throwable(Arc::new(to_thrown(e))))?;
        match Wrapped::<AttributeBag>::of(&bag) {
            Some(bag) => Ok(bag as Arc<dyn AttributeBagInterface>),
            None => Err(foundation::Error::new(
                foundation::Class::PhpTypeError,
                format!(
                    "Symfony\\Component\\HttpFoundation\\Session\\Session::__construct(): Argument #2 ($attributes) must be of type ?{ATTRIBUTE_BAG_INTERFACE}, {} given",
                    bag.debug_type()
                ),
            )),
        }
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
    register_marshalling_handler(registry);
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

/// The `TypeError` of the constructor argument `$name` of `class`.
fn argument_error(class: &str, position: i64, name: &str, type_name: &str) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{} (${name}) must be of type {type_name}",
            position + 1
        ),
    )
}

/// The `?MetadataBag $metaBag` argument of the storage factory `class`.
fn meta_bag(
    arguments: &PhpArray,
    position: i64,
    class: &str,
) -> Result<Option<Arc<MetadataBag>>, Error> {
    let value = argument(arguments, position, "metaBag");
    if value.is_null() {
        return Ok(None);
    }
    Wrapped::<MetadataBag>::of(&value)
        .map(Some)
        .ok_or_else(|| argument_error(class, position, "metaBag", &format!("?{METADATA_BAG}")))
}

/// The `AbstractProxy|\SessionHandlerInterface|null $handler` argument of
/// the storage factory `class` (a proxy is no container value here).
fn save_handler(
    arguments: &PhpArray,
    position: i64,
    class: &str,
) -> Result<Option<SaveHandler>, Error> {
    let value = argument(arguments, position, "handler");
    if value.is_null() {
        return Ok(None);
    }
    SessionHandlerObject::handler(&value)
        .map(|handler| Some(SaveHandler::Handler(handler)))
        .ok_or_else(|| {
            argument_error(
                class,
                position,
                "handler",
                "Symfony\\Component\\HttpFoundation\\Session\\Storage\\Proxy\\AbstractProxy|SessionHandlerInterface|null",
            )
        })
}

/// The storage factory of `class`, as a value.
fn storage_factory(class: &'static str, factory: Arc<dyn SessionStorageFactoryInterface>) -> Value {
    Wrapped::value(class, &[SESSION_STORAGE_FACTORY_INTERFACE], factory)
}

/// Declares to `registry` the constructors of `SessionFactory`, the
/// storage factories, `MetadataBag` and the session handlers.
pub fn register_classes(registry: &mut ClassRegistry) {
    register_handlers(registry);
    add(registry, METADATA_BAG, |arguments| {
        let storage_key = string_argument(arguments, 0, "storageKey").map_or_else(
            || "_sf2_meta".to_owned(),
            |s| s.to_string_lossy().into_owned(),
        );
        let threshold = php_value::ops::to_int(&argument(arguments, 1, "updateThreshold"));
        let lifetime = argument(arguments, 2, "cookieLifetime");
        let lifetime = (!lifetime.is_null()).then(|| php_value::ops::to_int(&lifetime));
        let clock = ValueClock::of(&argument(arguments, 3, "clock"))
            .map(|clock| Arc::new(clock) as Arc<dyn PsrClockInterface>);
        Ok(Wrapped::value(
            METADATA_BAG,
            &[SESSION_BAG_INTERFACE],
            Arc::new(MetadataBag::new(storage_key, threshold, lifetime).with_clock(clock)),
        ))
    });
    add(registry, ATTRIBUTE_BAG, |arguments| {
        let storage_key = string_argument(arguments, 0, "storageKey").map_or_else(
            || "_sf2_attributes".to_owned(),
            |s| s.to_string_lossy().into_owned(),
        );
        Ok(Wrapped::value(
            ATTRIBUTE_BAG,
            &[SESSION_BAG_INTERFACE, ATTRIBUTE_BAG_INTERFACE],
            Arc::new(AttributeBag::new(storage_key).with_options(
                argument(arguments, 1, "isolate").is_truthy(),
                argument(arguments, 2, "debug").is_truthy(),
            )),
        ))
    });
    add(registry, MOCK_FILE_SESSION_STORAGE_FACTORY, |arguments| {
        let save_path = string_argument(arguments, 0, "savePath").map(|s| s.as_bytes().to_vec());
        let name = string_argument(arguments, 1, "name").map_or_else(
            || "MOCKSESSID".to_owned(),
            |s| s.to_string_lossy().into_owned(),
        );
        let meta_bag = meta_bag(arguments, 2, MOCK_FILE_SESSION_STORAGE_FACTORY)?;
        Ok(storage_factory(
            MOCK_FILE_SESSION_STORAGE_FACTORY,
            Arc::new(MockFileSessionStorageFactory::new(
                save_path, name, meta_bag,
            )),
        ))
    });
    add(registry, NATIVE_SESSION_STORAGE_FACTORY, |arguments| {
        let options = match argument(arguments, 0, "options") {
            Value::Array(options) => options,
            _ => PhpArray::new(),
        };
        Ok(storage_factory(
            NATIVE_SESSION_STORAGE_FACTORY,
            Arc::new(NativeSessionStorageFactory::new(
                options,
                save_handler(arguments, 1, NATIVE_SESSION_STORAGE_FACTORY)?,
                meta_bag(arguments, 2, NATIVE_SESSION_STORAGE_FACTORY)?,
                argument(arguments, 3, "secure").is_truthy(),
            )),
        ))
    });
    add(registry, PHP_BRIDGE_SESSION_STORAGE_FACTORY, |arguments| {
        Ok(storage_factory(
            PHP_BRIDGE_SESSION_STORAGE_FACTORY,
            Arc::new(PhpBridgeSessionStorageFactory::new(
                save_handler(arguments, 0, PHP_BRIDGE_SESSION_STORAGE_FACTORY)?,
                meta_bag(arguments, 1, PHP_BRIDGE_SESSION_STORAGE_FACTORY)?,
                argument(arguments, 2, "secure").is_truthy(),
            )),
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
            Arc::new(SessionFactory::new(
                stack,
                storage_factory,
                reporter,
                attribute_bag_factory(&argument(arguments, 3, "attributeBagFactory")),
            )),
        ))
    });
}

/// A marshaller of symfony/cache as the marshaller of the sessions.
#[derive(Debug)]
struct CacheMarshaller(Arc<dyn symfony_cache::marshaller::MarshallerInterface>);

impl MarshallerInterface for CacheMarshaller {
    fn marshall(&self, values: &PhpArray, failed: &mut PhpArray) -> HandlerResult<PhpArray> {
        let values: Vec<_> = values
            .iter()
            .map(|(key, value)| (key.bytes().to_vec(), value.clone()))
            .collect();
        let (values, ids) = self.0.marshall(&values)?;
        *failed = ids
            .into_iter()
            .map(|id| Value::from(PhpString::from(id)))
            .enumerate()
            .map(|(i, id)| (Key::Int(i64::try_from(i).unwrap_or(i64::MAX)), id))
            .collect();
        Ok(values
            .into_iter()
            .map(|(id, value)| (Key::from(PhpString::from(id)), Value::from(value)))
            .collect())
    }

    fn unmarshall(&self, value: &PhpString) -> HandlerResult<Value> {
        self.0.unmarshall(value.as_bytes())
    }
}

/// `session.marshaller` and `session.marshalling_handler`.
fn register_marshalling_handler(registry: &mut ClassRegistry) {
    add_class(
        registry,
        identity_marshaller::CLASS,
        &[symfony_cache::marshaller::MARSHALLER_INTERFACE],
        |_| {
            let marshaller = Arc::new(IdentityMarshaller) as Arc<dyn MarshallerInterface>;
            Ok(Service::new(identity_marshaller::CLASS, marshaller)
                .implementing(&[symfony_cache::marshaller::MARSHALLER_INTERFACE])
                .into_value())
        },
    );
    add(registry, marshalling_session_handler::CLASS, |arguments| {
        let class = marshalling_session_handler::CLASS;
        let handler = typed_argument(
            arguments,
            class,
            (0, "handler"),
            "Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\AbstractSessionHandler",
            SessionHandlerObject::handler,
        )?;
        let marshaller = typed_argument(
            arguments,
            class,
            (1, "marshaller"),
            symfony_cache::marshaller::MARSHALLER_INTERFACE,
            |given| {
                if let Some(marshaller) = Service::<Arc<dyn MarshallerInterface>>::of(given) {
                    return Some(Arc::clone(marshaller));
                }
                let given = given.as_object()?.downcast_ref::<MarshallerObject>()?;
                Some(Arc::new(CacheMarshaller(Arc::clone(&given.0))) as _)
            },
        )?;
        MarshallingSessionHandler::new(handler, marshaller)
            .map(|handler| SessionHandlerObject::value(Arc::new(handler)))
            .map_err(|e| handler_error(&(Arc::new(e) as Throwable)))
    });
}
