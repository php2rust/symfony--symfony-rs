//! The `Log` namespace: [`Logger`], and its class for a container's
//! class registry ([`register_classes`]): a container's `logger` service
//! is then a `LoggerObject` (symfony-dependency-injection), which
//! `logger_of()` gives back.
//!
//! Upstream: none

#[cfg(feature = "monolog")]
pub mod debug_logger_configurator;
pub mod debug_logger_interface;
pub mod logger;

use std::sync::Arc;

pub use debug_logger_interface::DebugLoggerInterface;
pub use logger::Logger;
use logger::Output;
use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_log::ContextValue;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::logger_object::{
    INVALID_ARGUMENT_EXCEPTION, LOGGER_INTERFACE, LoggerObject,
};
use symfony_dependency_injection::{Error, ErrorKind};
use symfony_http_foundation::request_stack_object::RequestStackObject;

/// `Symfony\Component\HttpKernel\Log\Logger`.
pub const LOGGER: &str = "Symfony\\Component\\HttpKernel\\Log\\Logger";
/// `Symfony\Component\HttpKernel\Log\DebugLoggerInterface`.
const DEBUG_LOGGER_INTERFACE: &str = "Symfony\\Component\\HttpKernel\\Log\\DebugLoggerInterface";

/// A `Logger` as a PHP object, with `clear()` and `enableDebug()`.
pub fn logger_object(logger: Arc<Logger>) -> LoggerObject {
    let own = Arc::clone(&logger);
    let source: Arc<dyn std::any::Any + Send + Sync> = Arc::clone(&logger) as _;
    LoggerObject::new(LOGGER, logger)
        .with_source(source)
        .with_interfaces(&[DEBUG_LOGGER_INTERFACE])
        .with_methods(&["clear", "enableDebug"], move |method, _| {
            match method {
                "clear" => own.clear(),
                _ => own.enable_debug(),
            }
            Some(Ok(Value::Null))
        })
}

/// The `DebugLoggerInterface` a logger value is: a [`Logger`] made by
/// [`logger_object`].
pub fn debug_logger_of(value: &Value) -> Option<Arc<dyn DebugLoggerInterface>> {
    let source = symfony_dependency_injection::logger_object::logger_source_of(value)?;
    source
        .downcast::<Logger>()
        .ok()
        .map(|logger| logger as Arc<dyn DebugLoggerInterface>)
}

/// `(int) ($_ENV['SHELL_VERBOSITY'] ?? $_SERVER['SHELL_VERBOSITY'] ??
/// 0)`.
fn shell_verbosity() -> i64 {
    symfony_console::env::env("SHELL_VERBOSITY")
        .or_else(|| symfony_console::env::server("SHELL_VERBOSITY"))
        .map_or(0, |v| {
            php2rs_compatibility_tools::value::ops::to_int(&Value::from(v.as_str()))
        })
}

fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or(Value::Null)
}

fn type_error(position: usize, name: &str, expected: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{LOGGER}::__construct(): Argument #{position} (${name}) must be of type {expected}, {} given",
            given.value_name()
        ),
    )
}

/// `$formatter` as a closure the logger calls.
fn formatter_of(closure: Closure) -> Arc<logger::Formatter> {
    Arc::new(move |level, message, context| {
        let mut array = PhpArray::new();
        for (key, value) in context {
            let value = match value {
                ContextValue::String(s) => Value::from(s.as_str()),
                ContextValue::Value(v) => v.clone(),
                ContextValue::Exception(e) => Value::from(e.to_string()),
            };
            array.insert(key.as_str(), value);
        }
        closure
            .invoke(&[
                Value::from(level.as_str()),
                Value::from(message),
                Value::Array(array),
            ])
            .ok()
            .and_then(|v| v.to_php_string())
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
    })
}

/// `new Logger($minLevel, $output, $formatter, $requestStack, $debug)`
/// from a container's arguments.
fn construct(arguments: &PhpArray) -> symfony_dependency_injection::Result<Value> {
    let min_level = match argument(arguments, 0, "minLevel") {
        Value::Null => None,
        Value::String(level) => Some(level.to_string_lossy().into_owned()),
        other => return Err(type_error(1, "minLevel", "?string", &other)),
    };
    let output = match argument(arguments, 1, "output") {
        Value::Null => Output::ErrorLog,
        Value::String(path) => Output::Path(path.to_string_lossy().into_owned()),
        other => return Err(type_error(2, "output", "string|resource|null", &other)),
    };
    let formatter = match argument(arguments, 2, "formatter") {
        Value::Null => None,
        value => match Closure::from_value(&value) {
            Some(closure) => Some(formatter_of(closure.clone())),
            None => return Err(type_error(3, "formatter", "?callable", &value)),
        },
    };
    let debug = argument(arguments, 4, "debug").is_truthy();
    let logger = Logger::new(
        min_level.as_deref(),
        output,
        formatter,
        RequestStackObject::stack(&argument(arguments, 3, "requestStack")),
        debug,
        shell_verbosity(),
    )
    .map_err(|e| Error::new(ErrorKind::Other(INVALID_ARGUMENT_EXCEPTION.to_owned()), e.0))?;
    Ok(logger_object(Arc::new(logger)).into_value())
}

/// Declares to `registry` the `Logger` class with its constructor, and its
/// interfaces when the registry does not know them yet.
pub fn register_classes(registry: &mut ClassRegistry) {
    for interface in [LOGGER_INTERFACE, DEBUG_LOGGER_INTERFACE] {
        if registry.class(interface).is_none() {
            registry.add_class(ClassMetadata::interface(interface));
        }
    }
    registry.add_implementation(
        ClassMetadata::class(LOGGER)
            .with_interfaces(&[LOGGER_INTERFACE, DEBUG_LOGGER_INTERFACE])
            .with_constructor(construct),
    );
}
