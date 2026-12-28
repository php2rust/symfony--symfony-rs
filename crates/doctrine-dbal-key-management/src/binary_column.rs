//! Port of the trait `BinaryColumn`.
//!
//! Upstream: symfony/doctrine-dbal-key-management BinaryColumn.php

use php2rs_compatibility_tools::value::stream::stream_get_contents;
use php2rs_compatibility_tools::value::{PhpString, Thrown, Value};

/// `self::bytes($value)`: a driver can give a binary column as a stream.
///
/// # Errors
///
/// What the stream throws, and PHP's `TypeError` for a value that is no
/// text; `class` is the one that uses the trait.
pub fn bytes(class: &str, value: &Value) -> Result<PhpString, Thrown> {
    match value {
        Value::Resource(stream) if stream.is_open() => {
            Ok(stream_get_contents(stream, None, -1)?.unwrap_or_default())
        }
        Value::Null => Ok(PhpString::default()),
        value => value.to_php_string_or_stringable().ok_or_else(|| {
            Thrown::new(
                "TypeError",
                format!(
                    "{class}::bytes(): Return value must be of type string, {} returned",
                    value.debug_type()
                ),
                0,
            )
        }),
    }
}
