//! The constructors of the session services of `FrameworkBundle`
//! (`Resources/config/session.php`): `session.factory` (a
//! `SessionFactory` whose usage reporter is a `[$object, 'method']`
//! callable), the `session.storage.factory.mock_file` storage factory and
//! its inline `MetadataBag`. Not upstream's.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{Key, Object, PhpArray, PhpObject, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_foundation::session::UsageReporter;
use symfony_http_foundation::session::session_factory::SessionFactory;
use symfony_http_foundation::session::storage::metadata_bag::MetadataBag;
use symfony_http_foundation::session::storage::mock_file_session_storage_factory::MockFileSessionStorageFactory;
use symfony_http_foundation::session::storage::session_storage_factory_interface::SessionStorageFactoryInterface;
use symfony_http_foundation::session_object::{SESSION_FACTORY, SessionFactoryObject};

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

/// Declares to `registry` the constructors of `SessionFactory`,
/// `MockFileSessionStorageFactory` and `MetadataBag`.
pub fn register_classes(registry: &mut ClassRegistry) {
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
