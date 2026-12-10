//! The core form types (`Extension/Core/Type`).
//!
//! Upstream: none

pub mod base_type;
pub mod form_type;
pub mod text_type;
pub mod transformation_failure_extension;

pub use form_type::FormType;
use php_value::{Key, PhpArray, Thrown, Value};
use symfony_options_resolver::exception::Error as ResolverError;
pub use text_type::TextType;
pub use transformation_failure_extension::TransformationFailureExtension;

use crate::exception::Error;

/// `$options[$name]`, or `null`.
pub(crate) fn option(options: &PhpArray, name: &str) -> Value {
    options
        .get(&Key::from(name))
        .cloned()
        .unwrap_or(Value::Null)
}

/// `$options[$name]` as an array, or `[]`.
pub(crate) fn array_option(options: &PhpArray, name: &str) -> PhpArray {
    match options.get(&Key::from(name)) {
        Some(Value::Array(array)) => array.clone(),
        _ => PhpArray::new(),
    }
}

/// An options resolver error, thrown through a type's method.
pub(crate) fn resolver_error(error: &ResolverError) -> Error {
    Error::php(Thrown::new(
        error.class().name(),
        error.message().clone(),
        0,
    ))
}
