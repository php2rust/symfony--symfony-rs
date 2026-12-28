//! Port of symfony/json-streamer Attribute/StreamedName.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Attribute/StreamedName.php

use php2rs_compatibility_tools::value::{Key, Value};
use symfony_php_classes::Attribute;

use crate::{Error, Result};

/// The attribute's class.
pub const CLASS: &str = "Symfony\\Component\\JsonStreamer\\Attribute\\StreamedName";

/// `#[StreamedName($name)]`: the streamed property name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamedName {
    name: String,
}

impl StreamedName {
    /// `new StreamedName($name)`.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }

    /// `newInstance()` of the attribute.
    ///
    /// # Errors
    ///
    /// PHP's `ArgumentCountError` or `TypeError` for a wrong argument.
    pub fn from_attribute(attribute: &Attribute) -> Result<Self> {
        let argument = attribute
            .arguments
            .get(&Key::Int(0))
            .or_else(|| attribute.arguments.get(&Key::from("name")));
        match argument {
            Some(Value::String(name)) => Ok(Self::new(name.to_string_lossy().into_owned())),
            Some(other) => Err(Error::php(php2rs_compatibility_tools::value::Thrown::new(
                "TypeError",
                format!(
                    "{CLASS}::__construct(): Argument #1 ($name) must be of type string, {} given",
                    other.debug_type()
                ),
                0,
            ))),
            None => Err(Error::php(php2rs_compatibility_tools::value::Thrown::new(
                "ArgumentCountError",
                format!(
                    "Too few arguments to function {CLASS}::__construct(), 0 passed and exactly 1 expected"
                ),
                0,
            ))),
        }
    }

    /// `getName()`.
    pub fn name(&self) -> &str {
        &self.name
    }
}
