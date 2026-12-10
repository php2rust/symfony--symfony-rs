//! The class metadata a container creates the system cache pools from:
//! `AbstractAdapter::createSystemCache()` (the factory of `FrameworkBundle`'s
//! `cache.adapter.system`) and `new PhpFilesAdapter(...)`, giving a
//! [`PhpFilesAdapterObject`]. A logger argument is a container object:
//! the pool logs through its `log()` method.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use psr_log::{Context, ContextValue, LogLevel, LoggerInterface};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};

use crate::abstract_adapter::{self, AbstractAdapter};
use crate::array_adapter::{ArrayAdapter, ArrayAdapterObject};
use crate::exception::Exception;
use crate::php_files_adapter::{self, PhpFilesAdapter, PhpFilesAdapterObject};

/// A logger the container gives: its `log($level, $message, $context)`.
struct ObjectLogger(php_value::value::Object);

impl LoggerInterface for ObjectLogger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        let context: PhpArray = context
            .into_iter()
            .map(|(k, v)| {
                let value = match v {
                    ContextValue::String(s) => Value::from(s),
                    ContextValue::Value(v) => v,
                    ContextValue::Exception(e) => Value::from(e.to_string()),
                };
                (Key::from(k.as_str()), value)
            })
            .collect();
        // a logger that throws is not the pool's failure
        let _ = self.0.call_method(
            "log",
            &[
                Value::from(level.to_string()),
                Value::from(message),
                Value::Array(context),
            ],
        );
    }
}

fn argument(arguments: &PhpArray, i: i64, name: &str) -> Option<Value> {
    arguments
        .get(&Key::Int(i))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
}

fn string_argument(arguments: &PhpArray, i: i64, name: &str, default: &[u8]) -> Vec<u8> {
    argument(arguments, i, name)
        .filter(|v| !v.is_null())
        .and_then(|v| v.to_php_string())
        .map_or_else(|| default.to_vec(), |s| s.as_bytes().to_vec())
}

fn int_argument(arguments: &PhpArray, i: i64, name: &str) -> i64 {
    argument(arguments, i, name).map_or(0, |v| php_value::ops::to_int(&v))
}

fn error(e: &psr_cache::Throwable) -> Error {
    match Exception::of(&**e) {
        Some(e) => Error::new(ErrorKind::Other(e.class().to_owned()), e.message.clone()),
        None => Error::logic(e.to_string()),
    }
}

fn object(adapter: PhpFilesAdapter) -> Value {
    Value::new_object(PhpFilesAdapterObject(Arc::new(adapter)))
}

/// `AbstractAdapter::createSystemCache(string $namespace, int
/// $defaultLifetime, string $version, string $directory,
/// ?LoggerInterface $logger = null)`.
fn create_system_cache(arguments: &PhpArray) -> Result<Value> {
    let logger = match argument(arguments, 4, "logger") {
        Some(Value::Object(logger)) => {
            Some(Arc::new(ObjectLogger(logger)) as Arc<dyn LoggerInterface>)
        }
        _ => None,
    };
    let adapter = AbstractAdapter::create_system_cache(
        &string_argument(arguments, 0, "namespace", b""),
        int_argument(arguments, 1, "defaultLifetime"),
        &string_argument(arguments, 2, "version", b""),
        &string_argument(arguments, 3, "directory", b""),
        logger,
    )
    .map_err(|e| error(&e))?;
    Ok(object(adapter))
}

/// `new PhpFilesAdapter(string $namespace = '', int $defaultLifetime = 0,
/// ?string $directory = null, bool $appendOnly = false)`.
fn new_php_files_adapter(arguments: &PhpArray) -> Result<Value> {
    let directory = string_argument(arguments, 2, "directory", b"");
    let adapter = PhpFilesAdapter::create(
        &string_argument(arguments, 0, "namespace", b""),
        int_argument(arguments, 1, "defaultLifetime"),
        Some(&directory),
        argument(arguments, 3, "appendOnly").is_some_and(|v| v.is_truthy()),
    )
    .map_err(|e| error(&e))?;
    Ok(object(adapter))
}

/// `new ArrayAdapter(int $defaultLifetime = 0, bool $storeSerialized =
/// true, float $maxLifetime = 0, int $maxItems = 0, ?ClockInterface $clock
/// = null)`; a clock service is not ported.
fn new_array_adapter(arguments: &PhpArray) -> Result<Value> {
    if argument(arguments, 4, "clock").is_some_and(|clock| !clock.is_null()) {
        return Err(Error::logic(
            "A clock service is not ported: ArrayAdapter takes only null.",
        ));
    }
    let adapter = ArrayAdapter::with_options(
        int_argument(arguments, 0, "defaultLifetime"),
        argument(arguments, 1, "storeSerialized").is_none_or(|v| v.is_truthy()),
        argument(arguments, 2, "maxLifetime").map_or(0.0, |v| php_value::ops::to_float(&v)),
        int_argument(arguments, 3, "maxItems"),
        None,
    )
    .map_err(|e| error(&e))?;
    Ok(Value::new_object(ArrayAdapterObject(adapter)))
}

/// Registers `AbstractAdapter::createSystemCache()` and the
/// `PhpFilesAdapter` and `ArrayAdapter` constructors; the metadata the registry already has
/// (recorded from PHP) is kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let mut abstract_adapter = registry.class(abstract_adapter::CLASS).map_or_else(
        || ClassMetadata::class(abstract_adapter::CLASS).with_abstract(true),
        |c| (*c).clone(),
    );
    let implementation = MethodMetadata::default()
        .with_implementation(create_system_cache)
        .implementation;
    match abstract_adapter
        .methods
        .iter_mut()
        .find(|m| m.name.eq_ignore_ascii_case("createSystemCache"))
    {
        Some(method) => method.implementation = implementation,
        None => abstract_adapter.methods.push(
            MethodMetadata::public("createSystemCache")
                .with_static(true)
                .with_return_type("Symfony\\Component\\Cache\\Adapter\\AdapterInterface")
                .with_implementation(create_system_cache),
        ),
    }
    registry.add_class(abstract_adapter);

    let php_files = registry
        .class(php_files_adapter::CLASS)
        .map_or_else(
            || {
                ClassMetadata::class(php_files_adapter::CLASS)
                    .with_parent(abstract_adapter::CLASS)
                    .with_interfaces(&[super::PRUNEABLE_INTERFACE])
            },
            |c| (*c).clone(),
        )
        .with_constructor(new_php_files_adapter);
    registry.add_class(php_files);

    let array = registry
        .class(ArrayAdapter::CLASS)
        .map_or_else(
            || ClassMetadata::class(ArrayAdapter::CLASS),
            |c| (*c).clone(),
        )
        .with_constructor(new_array_adapter);
    registry.add_class(array);
}
