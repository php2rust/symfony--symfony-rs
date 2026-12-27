//! The PHP functions that service definitions call as factories, for a
//! container's class registry: `implode()`, `sys_get_temp_dir()` and
//! `hash()` (the `xxh64` algorithm), which make the path of the `flock`
//! lock store (`lock.php`), and `current()`, which gives a service of the
//! application under another id (`KeyManagementBundle`).
//!
//! Upstream: none

use php_value::{PhpArray, PhpString, Value};

use super::service::argument;
use crate::class_metadata::{ClassRegistry, FunctionMetadata, Implementation};
use crate::exception::{Error, ErrorKind, Result};

fn text(value: &Value) -> PhpString {
    value.to_php_string().unwrap_or_default()
}

/// `implode($separator, $array)`.
fn implode(arguments: &PhpArray) -> Result<Value> {
    let separator = text(&argument(arguments, 0, "separator"));
    let Value::Array(array) = argument(arguments, 1, "array") else {
        return Err(Error::new(
            ErrorKind::Other("TypeError".to_owned()),
            "implode(): Argument #2 ($array) must be of type ?array, string given",
        ));
    };
    let mut joined = Vec::new();
    for (i, value) in array.values().enumerate() {
        if i > 0 {
            joined.extend_from_slice(separator.as_bytes());
        }
        joined.extend_from_slice(text(value).as_bytes());
    }
    Ok(Value::String(PhpString::from(joined)))
}

/// `hash($algo, $data)`: the `xxh64` algorithm only.
fn hash(arguments: &PhpArray) -> Result<Value> {
    let algo = text(&argument(arguments, 0, "algo"));
    if !algo.as_bytes().eq_ignore_ascii_case(b"xxh64") {
        return Err(Error::new(
            ErrorKind::Other("LogicException".to_owned()),
            format!(
                "hash() with the algorithm \"{}\" is not ported for container factories.",
                algo.to_string_lossy()
            ),
        ));
    }
    let data = text(&argument(arguments, 1, "data"));
    let digest = twox_hash::XxHash64::oneshot(0, data.as_bytes());
    Ok(Value::from(format!("{digest:016x}")))
}

/// `current($array)` of an argument that nobody has iterated: its first
/// element, or `false`.
fn current(arguments: &PhpArray) -> Result<Value> {
    match argument(arguments, 0, "array") {
        Value::Array(array) => Ok(array.values().next().cloned().unwrap_or(Value::Bool(false))),
        given => Err(Error::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "current(): Argument #1 ($array) must be of type array, {} given",
                given.debug_type()
            ),
        )),
    }
}

/// `sys_get_temp_dir()`: `$TMPDIR` (without a trailing slash) or `/tmp`;
/// on Windows `GetTempPath()` without its trailing `\\`.
fn sys_get_temp_dir() -> String {
    let dir = std::env::temp_dir().to_string_lossy().into_owned();
    let separators: &[char] = if cfg!(windows) { &['/', '\\'] } else { &['/'] };
    match dir.trim_end_matches(separators) {
        "" => "/".to_owned(),
        trimmed => trimmed.to_owned(),
    }
}

fn function(name: &str, implementation: fn(&PhpArray) -> Result<Value>) -> FunctionMetadata {
    FunctionMetadata {
        name: name.to_owned(),
        implementation: Some(Implementation::new(implementation)),
        ..FunctionMetadata::default()
    }
}

/// Declares the functions to `registry`.
pub fn register_functions(registry: &mut ClassRegistry) {
    registry.add_function(function("implode", implode));
    registry.add_function(function("hash", hash));
    registry.add_function(function("current", current));
    registry.add_function(function("sys_get_temp_dir", |_| {
        Ok(Value::from(sys_get_temp_dir()))
    }));
}
