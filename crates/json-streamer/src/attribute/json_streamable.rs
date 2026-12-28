//! Port of symfony/json-streamer Attribute/JsonStreamable.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Attribute/JsonStreamable.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

/// The attribute's class.
pub const CLASS: &str = "Symfony\\Component\\JsonStreamer\\Attribute\\JsonStreamable";

/// `#[JsonStreamable]`: the class is streamed, as an object and as a list
/// (the cache warmer writes their files ahead of time).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's two promoted `bool` properties"
)]
pub struct JsonStreamable {
    /// `$asObject`.
    pub as_object: bool,
    /// `$asList`.
    pub as_list: bool,
}

impl Default for JsonStreamable {
    fn default() -> Self {
        Self {
            as_object: true,
            as_list: true,
        }
    }
}

impl JsonStreamable {
    /// `new JsonStreamable(...$arguments)`: positional or named
    /// arguments, `true` by default. The attribute's file has no
    /// `strict_types`, so a scalar is converted as a `bool` parameter
    /// converts it.
    pub fn from_arguments(arguments: &PhpArray) -> Self {
        let argument = |position: i64, name: &str| {
            arguments
                .get(&Key::Int(position))
                .or_else(|| arguments.get(&Key::from(name)))
                .is_none_or(Value::is_truthy)
        };
        Self {
            as_object: argument(0, "asObject"),
            as_list: argument(1, "asList"),
        }
    }

    /// `get_object_vars($attribute)`.
    pub fn vars(self) -> PhpArray {
        let mut vars = PhpArray::new();
        vars.insert("asObject", Value::Bool(self.as_object));
        vars.insert("asList", Value::Bool(self.as_list));
        vars
    }
}
