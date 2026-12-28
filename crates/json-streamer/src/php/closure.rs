//! A closure made from a callable (`$callable(...)`) as
//! `\ReflectionFunction` sees it: its name, the class it was called on,
//! whether it is user-defined or anonymous, and its signature for the type
//! resolver.
//!
//! Upstream: none

use std::fmt;

use php2rs_compatibility_tools::value::reflection::{
    MethodInfo, ParameterInfo, Type as ReflectionType,
};
use php2rs_compatibility_tools::value::{Key, Thrown, Value};
use symfony_type_info::reflection::Function;

/// A `\Closure` value transformer.
#[derive(Clone)]
pub struct Closure {
    /// The function or method: its name, declaring class (empty for a
    /// function), parameters and return type.
    function: MethodInfo,
    /// `getClosureCalledClass()`.
    called_class: Option<String>,
    kind: Kind,
    /// The callable it was made from.
    callable: Value,
}

impl fmt::Debug for Closure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Closure")
            .field("name", &self.function.name)
            .field("called_class", &self.called_class)
            .finish_non_exhaustive()
    }
}

/// PHPUnit's `assertEquals()` finds two closures equal: they have no
/// properties.
impl PartialEq for Closure {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for Closure {}

/// Where the closure's code comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A PHP internal function (`isUserDefined()` false).
    Internal,
    /// A user-defined function or method.
    User,
    /// A closure written in place (`isAnonymous()`).
    Anonymous,
}

/// The internal functions a value transformer names: their signatures.
fn internal_function(name: &str) -> Option<MethodInfo> {
    let lower = name.trim_start_matches('\\').to_ascii_lowercase();
    match lower.as_str() {
        "strtolower" | "strtoupper" => Some(
            MethodInfo::new(&lower)
                .parameter(ParameterInfo::new("string").typed("string"))
                .returns("string"),
        ),
        _ => None,
    }
}

impl Closure {
    /// `is_callable($value) ? $value(...) : null`: the closure of a
    /// function name, a `Class::method` string or a `[$classOrObject,
    /// 'method']` array.
    pub fn from_callable(value: &Value) -> Option<Self> {
        if !symfony_php_classes::is_callable(value) {
            return None;
        }
        let (class, method): (Option<(String, bool)>, String) = match value {
            Value::String(name) => {
                let name = name.to_string_lossy().into_owned();
                match name.split_once("::") {
                    Some((class, method)) => (Some((class.to_owned(), true)), method.to_owned()),
                    None => (None, name),
                }
            }
            Value::Array(array) => match (array.get(&Key::Int(0)), array.get(&Key::Int(1))) {
                (Some(Value::String(class)), Some(Value::String(method))) => (
                    Some((class.to_string_lossy().into_owned(), true)),
                    method.to_string_lossy().into_owned(),
                ),
                (Some(Value::Object(object)), Some(Value::String(method))) => (
                    Some((object.class().to_owned(), false)),
                    method.to_string_lossy().into_owned(),
                ),
                _ => return None,
            },
            _ => {
                return Some(Self {
                    function: MethodInfo::new("{closure}"),
                    called_class: None,
                    kind: Kind::Anonymous,
                    callable: value.clone(),
                });
            }
        };
        let Some((class, _)) = class else {
            let (function, kind) = internal_function(&method).map_or_else(
                || (MethodInfo::new(&method), Kind::User),
                |f| (f, Kind::Internal),
            );
            return Some(Self {
                function,
                called_class: None,
                kind,
                callable: value.clone(),
            });
        };
        let info = symfony_php_classes::class_info(&class)?;
        let function = info.get_method(&method)?.clone();
        Some(Self {
            function,
            called_class: Some(info.name),
            kind: Kind::User,
            callable: value.clone(),
        })
    }

    /// `getName()`.
    pub fn name(&self) -> &str {
        &self.function.name
    }

    /// `getClosureCalledClass()?->getName()`.
    pub fn called_class(&self) -> Option<&str> {
        self.called_class.as_deref()
    }

    /// `isUserDefined()`.
    pub fn is_user_defined(&self) -> bool {
        self.kind != Kind::Internal
    }

    /// `isAnonymous()`.
    pub fn is_anonymous(&self) -> bool {
        self.kind == Kind::Anonymous
    }

    /// `getParameters()[0]?->getType()`.
    pub fn first_parameter_type(&self) -> Option<&ReflectionType> {
        self.function.parameters.first()?.ty.as_ref()
    }

    /// `new \ReflectionFunction($closure)` for the type resolver.
    pub fn reflection(&self) -> Function<'_> {
        Function::Function {
            function: &self.function,
            scope_class: self.called_class.as_deref(),
        }
    }

    /// The name the generated code calls: `Class::method` for a method.
    pub fn function_name(&self) -> String {
        self.called_class.as_ref().map_or_else(
            || self.function.name.clone(),
            |class| format!("{class}::{}", self.function.name),
        )
    }

    /// `$closure(...$arguments)`.
    ///
    /// # Errors
    ///
    /// What the function throws.
    pub fn call(&self, arguments: &[Value]) -> Result<Value, Thrown> {
        symfony_php_classes::call(&self.callable, arguments)
    }
}
