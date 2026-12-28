//! Custom `JSONPath` functions: what upstream reads from a PSR-11
//! container of callables (`$functionsProvider`) and from
//! `$functionsMetadata`.
//!
//! A function takes the evaluated arguments as PHP values and returns
//! one; an `Err` is an `\Exception` it threw, which the crawler wraps.
//!
//! Upstream: symfony/json-path Nothing.php

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};

use crate::function_return_type::FunctionReturnType;

/// A custom function: `callable(mixed ...$arguments): mixed`.
pub type JsonPathFunction = Arc<dyn Fn(&[Value]) -> Result<Value, String> + Send + Sync>;

/// `ContainerInterface|ServiceProviderInterface` of the functions.
pub trait FunctionsProvider: Send + Sync {
    /// `has($name)`.
    fn has(&self, name: &str) -> bool;

    /// `get($name)`.
    fn get(&self, name: &str) -> Option<JsonPathFunction>;
}

/// A provider holding the functions by name.
#[derive(Clone, Default)]
pub struct FunctionsLocator {
    functions: HashMap<String, JsonPathFunction>,
}

impl FunctionsLocator {
    /// The provider of `functions`.
    pub fn new(functions: impl IntoIterator<Item = (String, JsonPathFunction)>) -> Self {
        Self {
            functions: functions.into_iter().collect(),
        }
    }
}

impl fmt::Debug for FunctionsLocator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FunctionsLocator")
            .field("functions", &self.functions.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl FunctionsProvider for FunctionsLocator {
    fn has(&self, name: &str) -> bool {
        self.functions.contains_key(name)
    }

    fn get(&self, name: &str) -> Option<JsonPathFunction> {
        self.functions.get(name).cloned()
    }
}

/// `$functionsMetadata[$name]`: `arity` and `return_type`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FunctionMetadata {
    /// `arity`.
    pub arity: Option<usize>,
    /// `return_type`.
    pub return_type: Option<FunctionReturnType>,
}

/// `Nothing::Nothing`: the result of a query that selects no node, as a
/// custom function receives it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Nothing;

impl Nothing {
    /// `Nothing::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\JsonPath\\Nothing";

    /// The enum case as a PHP value.
    pub fn value() -> Value {
        Value::Object(Arc::new(Self))
    }

    /// Whether `value` is the enum case.
    pub fn is(value: &Value) -> bool {
        matches!(value, Value::Object(object) if object.downcast_ref::<Self>().is_some())
    }
}

impl PhpObject for Nothing {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("name", Value::from("Nothing"));
        properties
    }
}
