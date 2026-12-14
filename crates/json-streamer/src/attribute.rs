//! The Attribute namespace of symfony/json-streamer: `#[JsonStreamable]`,
//! `#[StreamedName]` and `#[ValueTransformer]`, and `ReflectionAttribute::newInstance()` for
//! them.
//!
//! A class's attributes are those it declares in the class runtime
//! (`symfony_php_classes`). A user attribute class that extends
//! `ValueTransformer` gives its constructor here
//! ([`register_value_transformer`]).
//!
//! Upstream: none

pub mod json_streamable;
pub mod streamed_name;
pub mod value_transformer;

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

pub use json_streamable::JsonStreamable;
pub use streamed_name::StreamedName;
use symfony_php_classes::Attribute;
pub use value_transformer::ValueTransformer;

use crate::Result;

/// The constructor of a user attribute class that extends
/// `ValueTransformer`: what it passes on to `parent::__construct()`.
pub type ValueTransformerConstructor =
    Arc<dyn Fn(&Attribute) -> Result<ValueTransformer> + Send + Sync>;

static CONSTRUCTORS: LazyLock<RwLock<HashMap<String, ValueTransformerConstructor>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

fn key(class: &str) -> String {
    class.trim_start_matches('\\').to_ascii_lowercase()
}

/// Declares how `new $class(...)` makes the `ValueTransformer` of the
/// attribute class `class` (a subclass of `ValueTransformer`).
pub fn register_value_transformer(class: &str, constructor: ValueTransformerConstructor) {
    CONSTRUCTORS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(key(class), constructor);
}

/// `$reflectionProperty->getAttributes(StreamedName::class,
/// \ReflectionAttribute::IS_INSTANCEOF)[0]?->newInstance()`.
///
/// # Errors
///
/// What the constructor throws.
pub fn streamed_name(attributes: &[Attribute]) -> Result<Option<StreamedName>> {
    attributes
        .iter()
        .find(|a| symfony_php_classes::is_a(&a.name, streamed_name::CLASS))
        .map(StreamedName::from_attribute)
        .transpose()
}

/// `$reflectionProperty->getAttributes(ValueTransformer::class,
/// \ReflectionAttribute::IS_INSTANCEOF)[0]?->newInstance()`.
///
/// # Errors
///
/// What the constructor throws (`LogicException` without a transformer).
pub fn value_transformer(attributes: &[Attribute]) -> Result<Option<ValueTransformer>> {
    let Some(attribute) = attributes.iter().find(|a| {
        a.name.eq_ignore_ascii_case(value_transformer::CLASS)
            || symfony_php_classes::is_a(&a.name, value_transformer::CLASS)
            || CONSTRUCTORS
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .contains_key(&key(&a.name))
    }) else {
        return Ok(None);
    };
    if attribute
        .name
        .eq_ignore_ascii_case(value_transformer::CLASS)
    {
        return ValueTransformer::from_attribute(attribute).map(Some);
    }
    let constructor = CONSTRUCTORS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key(&attribute.name))
        .cloned();
    match constructor {
        Some(constructor) => constructor(attribute).map(Some),
        None => Err(crate::Error::runtime(format!(
            "Attribute class \"{}\" has no constructor in the port.",
            attribute.name
        ))),
    }
}
