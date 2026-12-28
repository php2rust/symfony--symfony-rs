//! The attributes that declare a form type on a data class
//! (`Attribute/`).
//!
//! Upstream: none

pub mod as_form_type;
pub mod form_field;

pub use as_form_type::AsFormType;
pub use form_field::FormField;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

/// The constructor argument at `position` or with the name `name`.
fn argument<'a>(arguments: &'a PhpArray, position: i64, name: &str) -> Option<&'a Value> {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
}

/// `$options`: an array argument, or `[]`.
fn options_argument(arguments: &PhpArray, position: i64) -> PhpArray {
    match argument(arguments, position, "options") {
        Some(Value::Array(options)) => options.clone(),
        _ => PhpArray::new(),
    }
}

/// A `?string` argument.
fn string_argument(arguments: &PhpArray, position: i64, name: &str) -> Option<String> {
    match argument(arguments, position, name) {
        Some(Value::String(string)) => Some(string.to_string_lossy().into_owned()),
        _ => None,
    }
}
