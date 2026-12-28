//! The `Command` namespace: the console commands of the cache pools, and
//! their constructors for a container's class registry.
//!
//! Upstream: none

pub mod cache_pool_clear_command;
pub mod cache_pool_delete_command;
pub mod cache_pool_invalidate_tags_command;
pub mod cache_pool_list_command;
pub mod cache_pool_prune_command;

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::reflection::engine::call;
use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::exception::{ConsoleError, Result};
use symfony_dependency_injection::argument::rewindable_generator::RewindableGenerator;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::{Error, ErrorKind};
use symfony_http_kernel::cache_clearer::Psr6CacheClearer;
use symfony_http_kernel::services::arc_of;

/// The constructors of the commands.
pub fn register_classes(registry: &mut ClassRegistry) {
    cache_pool_clear_command::register_classes(registry);
    cache_pool_delete_command::register_classes(registry);
    cache_pool_invalidate_tags_command::register_classes(registry);
    cache_pool_list_command::register_classes(registry);
    cache_pool_prune_command::register_classes(registry);
}

/// `$value->$method(...$arguments)`.
fn call_method(value: &Value, method: &str, arguments: &[Value]) -> Result<Value> {
    match value {
        Value::Object(object) => call(object, method, arguments).map_err(ConsoleError::Thrown),
        other => Err(ConsoleError::Thrown(Thrown::new(
            "Error",
            format!(
                "Call to a member function {method}() on {}",
                other.debug_type()
            ),
            0,
        ))),
    }
}

/// `$value instanceof $class`.
fn instance_of(value: &Value, class: &str) -> bool {
    value.as_object().is_some_and(|o| o.instance_of(class))
}

/// `(string) $value`.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// The strings of an array argument or option, in order.
fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map_or_default(|array| array.values().map(text).collect())
}

/// A constructor argument, by position or by name.
fn argument(arguments: &PhpArray, position: i64, name: &str) -> Option<Value> {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
}

/// The `Psr6CacheClearer` a constructor argument holds, or PHP's
/// `TypeError`.
fn pool_clearer(class: &str, position: usize, value: &Value) -> Result<Arc<Psr6CacheClearer>> {
    arc_of::<Psr6CacheClearer>(value).ok_or_else(|| {
        ConsoleError::Thrown(Thrown::new(
            "TypeError",
            format!(
                "{class}::__construct(): Argument #{position} ($poolClearer) must be of type {}, {} given",
                Psr6CacheClearer::CLASS,
                value.value_name()
            ),
            0,
        ))
    })
}

/// A `?array $poolNames` argument: `None` for null, or PHP's `TypeError`.
fn pool_names(class: &str, position: usize, value: Option<&Value>) -> Result<Option<Vec<String>>> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(value @ Value::Array(_)) => Ok(Some(strings(value))),
        Some(other) => Err(ConsoleError::Thrown(Thrown::new(
            "TypeError",
            format!(
                "{class}::__construct(): Argument #{position} ($poolNames) must be of type ?array, {} given",
                other.value_name()
            ),
            0,
        ))),
    }
}

/// `foreach ($iterable as $key => $value)` over a `RewindableGenerator`
/// or an array.
fn iterable_entries(value: &Value) -> Result<Vec<(String, Value)>> {
    if let Some(generator) =
        symfony_dependency_injection::object::downcast::<RewindableGenerator>(value)
    {
        let mut entries = Vec::new();
        for pair in generator.get_iterator() {
            let (key, service) = pair.map_err(|e| di_error(&e))?;
            entries.push((text(&key), service));
        }
        return Ok(entries);
    }
    Ok(value.as_array().map_or_default(|array| {
        array
            .iter()
            .map(|(k, v)| {
                let key = match k {
                    Key::Int(i) => i.to_string(),
                    Key::Str(s) => s.to_string_lossy().into_owned(),
                };
                (key, v.clone())
            })
            .collect()
    }))
}

/// A console error as the container's error, for a constructor.
fn constructor_error(error: &ConsoleError) -> Error {
    Error::new(ErrorKind::Other(error.class().to_owned()), error.message())
}

/// A container error as the exception PHP throws.
fn di_error(error: &Error) -> ConsoleError {
    ConsoleError::thrown_at(
        &error.class(),
        &error.message(),
        error.code(),
        error.previous().map(di_error),
        None,
    )
}
