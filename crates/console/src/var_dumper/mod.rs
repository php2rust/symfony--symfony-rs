//! symfony/var-dumper's console parts (feature `var-dumper`): the
//! `server:dump` command and its dump descriptors.
//!
//! They live here, not in symfony-var-dumper: var-dumper cannot depend on
//! console, which depends on var-dumper for `Helper\Dumper`.
//!
//! Upstream: none

pub mod cli_descriptor;
pub mod dump_descriptor_interface;
pub mod html_descriptor;
pub mod server_dump_command;

use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

/// `$array[$key]`, `None` when it is not set (`isset()`: missing or null).
fn isset<'a>(array: &'a PhpArray, key: &str) -> Option<&'a Value> {
    array.get(&Key::from(key)).filter(|v| !v.is_null())
}

/// `$array[$key]` as a string (`(string)`; `''` when missing or when the
/// cast throws).
fn string_at(array: &PhpArray, key: &str) -> String {
    isset(array, key)
        .and_then(|v| php_value::ops::to_string(v).ok())
        .map_or_else(String::new, |s| {
            String::from_utf8_lossy(s.as_bytes()).into_owned()
        })
}

/// `$array[$key]` as an array (an empty one when it is not an array).
fn array_at(array: &PhpArray, key: &str) -> PhpArray {
    match isset(array, key) {
        Some(Value::Array(a)) => a.clone(),
        _ => PhpArray::new(),
    }
}
