//! The form component for code that keeps PHP's shape: the form types, type
//! extensions, data transformers, data mappers, listeners and subscribers
//! of an application's own classes, and the builder, the configuration, the
//! events and the factory as PHP objects that this code calls by name.
//!
//! An object of an application goes into the component with
//! [`types::OwnFormType`] and the like, which call its methods by name. A
//! method that the class does not have does what `AbstractType` does.
//!
//! Upstream: none

pub mod builder;
pub mod config;
pub mod event;
pub mod factory;
pub mod failure;
pub mod form;
pub mod mapper;
pub mod request_handler;
pub mod transformer;
pub mod types;

use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, Value};

use crate::exception::Error;

/// What a call by name gives: `None` when there is no such method.
pub(crate) type Called = Option<Result<Value, Thrown>>;

/// The arguments of a call by name.
#[derive(Clone, Copy)]
pub(crate) struct Arguments<'a>(pub &'a [Value]);

impl Arguments<'_> {
    /// The argument at `index`, or `null`.
    pub fn get(self, index: usize) -> Value {
        self.0.get(index).cloned().unwrap_or_default()
    }

    /// A `string` argument.
    pub fn text(self, index: usize) -> String {
        self.optional_text(index).unwrap_or_default()
    }

    /// A `?string` argument.
    pub fn optional_text(self, index: usize) -> Option<String> {
        let value = self.0.get(index).filter(|value| !value.is_null())?;
        let text = value.to_php_string()?;
        Some(text.to_string_lossy().into_owned())
    }

    /// A `bool` argument.
    pub fn flag(self, index: usize, default: bool) -> bool {
        self.0.get(index).map_or(default, Value::is_truthy)
    }

    /// An `int` argument.
    pub fn integer(self, index: usize) -> Option<i64> {
        let value = self.0.get(index).filter(|value| !value.is_null())?;
        value.to_php_string()?.to_string_lossy().trim().parse().ok()
    }

    /// An `array` argument.
    pub fn array(self, index: usize) -> PhpArray {
        let array = self.0.get(index).and_then(Value::as_array);
        array.cloned().unwrap_or_default()
    }
}

/// The argument `$name` of `$method` is of the wrong type.
pub(crate) fn type_error(
    method: &str,
    (index, name): (usize, &str),
    kind: &str,
    given: &Value,
) -> Thrown {
    Thrown::new(
        "TypeError",
        format!(
            "{method}(): Argument #{} (${name}) must be of type {kind}, {} given",
            index + 1,
            given.debug_type()
        ),
        0,
    )
}

/// `$object->$method(...$arguments)`; `None` when the class has no such
/// method.
pub(crate) fn call_own(
    object: &Object,
    method: &str,
    arguments: &[Value],
) -> Result<Option<Value>, Error> {
    object
        .call_method(method, arguments)
        .transpose()
        .map_err(Error::from)
}

/// `name` as a `&'static str`, allocated once per distinct name.
pub(crate) fn intern(name: &str) -> &'static str {
    static NAMES: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut names = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(interned) = names.get(name) {
        return interned;
    }
    let interned: &'static str = Box::leak(name.to_owned().into_boxed_str());
    names.insert(interned);
    interned
}

/// Whether `class` is one of `classes`.
pub(crate) fn is_one_of(class: &str, classes: &[&str]) -> bool {
    let class = class.trim_start_matches('\\');
    classes
        .iter()
        .any(|known| known.eq_ignore_ascii_case(class))
}
