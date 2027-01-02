//! Reads the arguments of a method called by name, as PHP converts them
//! for a parameter of that type.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};

use crate::exception::{Detail, Error};

/// `(string) $arguments[$i]`, and `''` without it.
pub(crate) fn text(arguments: &[Value], i: usize) -> PhpString {
    arguments
        .get(i)
        .and_then(Value::to_php_string)
        .unwrap_or_default()
}

/// The list of texts in `$arguments[$i]`, which is an array or one text
/// (`string|array`).
pub(crate) fn texts(arguments: &[Value], i: usize) -> Vec<PhpString> {
    match arguments.get(i) {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(texts)) => texts.values().filter_map(Value::to_php_string).collect(),
        Some(text) => text.to_php_string().into_iter().collect(),
    }
}

/// A parameter of a method, as the message of a `TypeError` names it.
pub(crate) struct Parameter {
    pub(crate) class: &'static str,
    pub(crate) method: &'static str,
    pub(crate) position: usize,
    pub(crate) name: &'static str,
}

impl Parameter {
    /// The array given for the parameter, and `[]` without it.
    pub(crate) fn array(&self, arguments: &[Value]) -> Result<PhpArray, Thrown> {
        match arguments.get(self.position) {
            None => Ok(PhpArray::new()),
            Some(Value::Array(array)) => Ok(array.clone()),
            Some(other) => Err(self.wrong_type("array", other)),
        }
    }

    /// `TypeError`: `given` is not a `wanted`.
    pub(crate) fn wrong_type(&self, wanted: &str, given: &Value) -> Thrown {
        let Self {
            class,
            method,
            position,
            name,
        } = self;
        let message = format!(
            "{class}::{method}(): Argument #{} (${name}) must be of type {wanted}, {} given",
            position + 1,
            given.debug_type()
        );
        Thrown::new("TypeError", message, 0)
    }
}

/// An exception of routing, for PHP code.
pub(crate) fn thrown(error: &Error) -> Thrown {
    let thrown = Thrown::new(error.class().name(), error.message().clone(), 0);
    match error.detail() {
        Detail::AllowedMethods(methods) => {
            let methods = PhpArray::list(methods.iter().cloned().map(Value::String));
            thrown.with_property("allowedMethods", Value::Array(methods))
        }
        _ => thrown,
    }
}
