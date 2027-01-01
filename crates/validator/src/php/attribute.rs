//! PHP attributes (`#[...]`) as data: what `ReflectionClass`,
//! `ReflectionProperty` and `ReflectionMethod::getAttributes()` give, for
//! the classes a program declares. An attribute is its class and the
//! arguments of its constructor; `newInstance()` builds it. A `new X(...)`
//! inside the arguments is kept as such and built with them.
//!
//! Rust has no attributes to reflect at run time, so a program declares
//! them with [`declare`] (the tests declare the fixtures' attributes as
//! PHP recorded them).
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::constraints::arguments::{self, Arguments};
use crate::exception::Error;
use crate::validator::ConstraintObject;

/// An argument of an attribute, as written.
#[derive(Debug, Clone, PartialEq)]
pub enum Argument {
    /// A constant value.
    Value(Value),
    /// An array whose values may hold `new` expressions.
    Array(Vec<(Key, Self)>),
    /// `new $class(...$arguments)`.
    New(String, Vec<(Option<String>, Self)>),
}

impl Argument {
    /// The value PHP evaluates the argument to; a `new` constraint is a
    /// [`ConstraintObject`].
    ///
    /// # Errors
    ///
    /// What building a constraint throws, and PHP's `Error` for a class
    /// that is not a known constraint class.
    pub fn evaluate(&self) -> Result<Value, Error> {
        match self {
            Self::Value(value) => Ok(value.clone()),
            Self::Array(pairs) => {
                let mut array = PhpArray::new();
                for (key, value) in pairs {
                    array.insert(key.clone(), value.evaluate()?);
                }
                Ok(Value::Array(array))
            }
            Self::New(class, list) => Ok(ConstraintObject::value(arguments::new_constraint(
                class,
                evaluate(list)?,
            )?)),
        }
    }
}

/// The evaluated arguments of a call.
fn evaluate(list: &[(Option<String>, Argument)]) -> Result<Arguments, Error> {
    list.iter()
        .map(|(name, argument)| Ok((name.clone(), argument.evaluate()?)))
        .collect::<Result<Vec<_>, Error>>()
        .map(Arguments)
}

/// An attribute: `ReflectionAttribute`.
#[derive(Debug, Clone, PartialEq)]
pub struct Attribute {
    /// `getName()`: the attribute's class.
    pub name: String,
    /// The constructor's arguments, as written.
    pub arguments: Vec<(Option<String>, Argument)>,
}

impl Attribute {
    /// An attribute of class `name` without arguments.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.trim_start_matches('\\').to_owned(),
            arguments: Vec::new(),
        }
    }

    /// One more positional argument.
    #[must_use]
    pub fn with(mut self, argument: Argument) -> Self {
        self.arguments.push((None, argument));
        self
    }

    /// One more named argument.
    #[must_use]
    pub fn named(mut self, name: &str, argument: Argument) -> Self {
        self.arguments.push((Some(name.to_owned()), argument));
        self
    }

    /// `getArguments()`, evaluated.
    ///
    /// # Errors
    ///
    /// What building a nested constraint throws.
    pub fn get_arguments(&self) -> Result<Arguments, Error> {
        evaluate(&self.arguments)
    }
}

/// The attributes of a class: on the class, and on each property and
/// method the class itself declares, in reflection order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClassAttributes {
    pub class: Vec<Attribute>,
    pub properties: Vec<(String, Vec<Attribute>)>,
    pub methods: Vec<(String, Vec<Attribute>)>,
}

static DECLARED: LazyLock<RwLock<HashMap<String, Arc<ClassAttributes>>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

fn key(class: &str) -> String {
    class.trim_start_matches('\\').to_ascii_lowercase()
}

/// Declares the attributes of `class`.
pub fn declare(class: &str, attributes: ClassAttributes) {
    DECLARED
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(key(class), Arc::new(attributes));
}

/// Declares that `class` has no attributes, when nothing declared it: the
/// class of an object exists, also when it is a class of a port that
/// declares only the object.
pub(crate) fn declare_class_of_object(class: &str) {
    DECLARED
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .entry(key(class))
        .or_default();
}

/// The attributes of `class`, if it declared any.
pub fn get(class: &str) -> Option<Arc<ClassAttributes>> {
    DECLARED
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key(class))
        .cloned()
}
