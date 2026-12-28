//! Port of Symfony\Component\Messenger\Attribute\AsMessageMiddleware: the
//! `#[AsMessageMiddleware]` attribute, read from the arguments of its
//! reflected attribute (`AttributeMetadata`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Attribute/AsMessageMiddleware.php

use php2rs_compatibility_tools::value::{Key, Value};
use symfony_dependency_injection::class_metadata::AttributeMetadata;

/// `AsMessageMiddleware`: adds a middleware to a message bus.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsMessageMiddleware {
    /// The id of the bus to add the middleware to, or `*` for all buses.
    pub bus: String,
    /// Middleware of the same bus this one runs before: `null`, a string
    /// or a list of strings.
    pub before: Value,
    /// Middleware of the same bus this one runs after.
    pub after: Value,
}

impl AsMessageMiddleware {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Attribute\\AsMessageMiddleware";

    /// The attribute from its reflected arguments (positional or named).
    pub fn from_metadata(attribute: &AttributeMetadata) -> Self {
        let argument = |position: i64, name: &str| {
            attribute
                .arguments
                .get(&Key::Int(position))
                .or_else(|| attribute.arguments.get(&Key::from(name)))
                .cloned()
                .unwrap_or(Value::Null)
        };
        Self {
            bus: argument(0, "bus")
                .to_php_string()
                .map_or_else(String::new, |bus| bus.to_string_lossy().into_owned()),
            before: argument(1, "before"),
            after: argument(2, "after"),
        }
    }
}
