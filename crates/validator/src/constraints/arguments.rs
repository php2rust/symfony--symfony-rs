//! `new $class(...$arguments)` for constraint classes: the arguments of a
//! PHP call (positional and named) bound to the constructor's parameters
//! as PHP binds them, then read with PHP's coercions for the declared
//! types. The attribute loader builds the constraints of `#[...]`
//! attributes this way, and the file loaders build theirs from options
//! arrays (`new $className(...$options)`).
//!
//! PHP adds where the call was (`in <file> on line <n>`, `called in ...`)
//! to some of these messages; a port has no PHP file, so its messages end
//! before that part.
//!
//! The constraint classes are in a registry: the built-in ones, and the
//! ones an application adds with [`register`].
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};

use crate::ConstraintRef;
use crate::constraints::composite::Nested;
use crate::constraints::{Common, object_constraint};
use crate::exception::{Class, Error};
use crate::validator::ConstraintObject;

/// The arguments of a call, in order: a named one has its name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Arguments(pub Vec<(Option<String>, Value)>);

impl Arguments {
    /// No arguments.
    pub fn new() -> Self {
        Self::default()
    }

    /// Positional arguments.
    pub fn positional(values: impl IntoIterator<Item = Value>) -> Self {
        Self(values.into_iter().map(|value| (None, value)).collect())
    }

    /// One more positional argument.
    #[must_use]
    pub fn with(mut self, value: Value) -> Self {
        self.0.push((None, value));
        self
    }

    /// One more named argument.
    #[must_use]
    pub fn named(mut self, name: &str, value: Value) -> Self {
        self.0.push((Some(name.to_owned()), value));
        self
    }

    /// `...$array`: an integer key is a positional argument, a string key
    /// a named one.
    ///
    /// # Errors
    ///
    /// PHP's `Error` for a positional argument after a named one.
    pub fn unpack(array: &PhpArray) -> Result<Self, Error> {
        let mut arguments = Vec::with_capacity(array.len());
        let mut named = false;
        for (key, value) in array.iter() {
            match key {
                Key::Int(_) if named => {
                    return Err(php_error(
                        "Error",
                        "Cannot use positional argument after named argument during unpacking",
                    ));
                }
                Key::Int(_) => arguments.push((None, value.clone())),
                Key::Str(name) => {
                    named = true;
                    arguments.push((Some(name.to_string_lossy().into_owned()), value.clone()));
                }
            }
        }
        Ok(Self(arguments))
    }
}

/// An exception of PHP's own class `class`.
fn php_error(class: &str, message: impl Into<String>) -> Error {
    Error::php(Thrown::new(class, message.into(), 0))
}

/// A constructor's parameters: their names in order, and how many of the
/// first ones have no default.
#[derive(Debug, Clone, Copy)]
pub struct Signature {
    pub class: &'static str,
    pub parameters: &'static [&'static str],
    pub required: usize,
}

/// The arguments bound to the parameters of a [`Signature`].
#[derive(Debug)]
pub struct Bound {
    signature: Signature,
    values: Vec<Option<Value>>,
}

impl Bound {
    /// Binds `arguments` as PHP does: positional ones in order (extra ones
    /// are ignored, as for any PHP function without variadics), named ones
    /// by name.
    ///
    /// # Errors
    ///
    /// PHP's `Error` for an unknown named parameter or one given twice,
    /// and `ArgumentCountError` when a required parameter is missing.
    pub fn bind(signature: Signature, arguments: Arguments) -> Result<Self, Error> {
        let mut values: Vec<Option<Value>> = vec![None; signature.parameters.len()];
        let mut position = 0;
        let mut passed = 0;
        for (name, value) in arguments.0 {
            passed += 1;
            match name {
                None => {
                    if let Some(slot) = values.get_mut(position) {
                        *slot = Some(value);
                    }
                    position += 1;
                }
                Some(name) => {
                    let index = signature
                        .parameters
                        .iter()
                        .position(|p| *p == name)
                        .ok_or_else(|| {
                            php_error("Error", format!("Unknown named parameter ${name}"))
                        })?;
                    let slot = &mut values[index];
                    if slot.is_some() {
                        return Err(php_error(
                            "Error",
                            format!("Named parameter ${name} overwrites previous argument"),
                        ));
                    }
                    *slot = Some(value);
                }
            }
        }
        if let Some(missing) = values[..signature.required]
            .iter()
            .position(Option::is_none)
        {
            let function = format!("{}::__construct()", signature.class);
            let message = if passed < signature.required && missing >= passed {
                format!(
                    "Too few arguments to function {function}, {passed} passed and {} {} expected",
                    if signature.required == signature.parameters.len() {
                        "exactly"
                    } else {
                        "at least"
                    },
                    signature.required
                )
            } else {
                format!(
                    "{function}: Argument #{} (${}) not passed",
                    missing + 1,
                    signature.parameters[missing]
                )
            };
            return Err(php_error("ArgumentCountError", message));
        }
        Ok(Self { signature, values })
    }

    fn index(&self, name: &str) -> usize {
        self.signature
            .parameters
            .iter()
            .position(|p| *p == name)
            .unwrap_or(usize::MAX)
    }

    /// The argument of parameter `name`; `null` when it was not given.
    pub fn take(&mut self, name: &str) -> Value {
        let index = self.index(name);
        self.values
            .get_mut(index)
            .and_then(Option::take)
            .unwrap_or_default()
    }

    /// The argument of parameter `name` if it was given.
    pub fn take_given(&mut self, name: &str) -> Option<Value> {
        let index = self.index(name);
        self.values.get_mut(index).and_then(Option::take)
    }

    /// A `string` parameter with a default: `None` when it was not given.
    ///
    /// # Errors
    ///
    /// A `TypeError` for `null`, an array or an object without
    /// `__toString()`.
    pub fn string_with_default(&mut self, name: &str) -> Result<Option<String>, Error> {
        match self.take_given(name) {
            None => Ok(None),
            Some(Value::Null) => Err(self.type_error(name, "string", &Value::Null)),
            Some(value) => {
                let index = self.index(name);
                if let Some(slot) = self.values.get_mut(index) {
                    *slot = Some(value);
                }
                self.string(name)
            }
        }
    }

    /// PHP's `TypeError` for the argument of `name`.
    fn type_error(&self, name: &str, ty: &str, value: &Value) -> Error {
        php_error(
            "TypeError",
            format!(
                "{}::__construct(): Argument #{} (${name}) must be of type {ty}, {} given",
                self.signature.class,
                self.index(name).saturating_add(1),
                value.debug_type()
            ),
        )
    }

    /// A `?string` parameter.
    ///
    /// # Errors
    ///
    /// A `TypeError` for an array or an object without `__toString()`.
    pub fn string(&mut self, name: &str) -> Result<Option<String>, Error> {
        Ok(self
            .php_string(name)?
            .map(|s| s.to_string_lossy().into_owned()))
    }

    /// A `?string` parameter, as bytes.
    ///
    /// # Errors
    ///
    /// A `TypeError` for an array or an object without `__toString()`.
    pub fn php_string(&mut self, name: &str) -> Result<Option<PhpString>, Error> {
        match self.take(name) {
            Value::Null => Ok(None),
            Value::String(s) => Ok(Some(s)),
            value @ (Value::Array(_) | Value::Object(_)) => match &value {
                Value::Object(_) => value
                    .to_php_string()
                    .map(Some)
                    .ok_or_else(|| self.type_error(name, "?string", &value)),
                _ => Err(self.type_error(name, "?string", &value)),
            },
            value => Ok(value.to_php_string()),
        }
    }

    /// A `?bool` parameter.
    ///
    /// # Errors
    ///
    /// A `TypeError` for an array or an object.
    pub fn bool(&mut self, name: &str) -> Result<Option<bool>, Error> {
        match self.take(name) {
            Value::Null => Ok(None),
            Value::Bool(b) => Ok(Some(b)),
            value @ (Value::Array(_) | Value::Object(_)) => {
                Err(self.type_error(name, "?bool", &value))
            }
            value => Ok(Some(value.is_truthy())),
        }
    }

    /// A `?int` parameter.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a value that is not an integer, a float without
    /// fraction, a bool or an integer string.
    pub fn int(&mut self, name: &str) -> Result<Option<i64>, Error> {
        match self.take(name) {
            Value::Null => Ok(None),
            Value::Int(i) => Ok(Some(i)),
            Value::Bool(b) => Ok(Some(i64::from(b))),
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a float without fraction in i64's range"
            )]
            Value::Float(f)
                if f.fract() == 0.0
                    && (-9_223_372_036_854_775_808.0..9.223_372_036_854_776e18).contains(&f) =>
            {
                Ok(Some(f as i64))
            }
            Value::String(s) if s.to_string_lossy().trim().parse::<i64>().is_ok() => {
                Ok(s.to_string_lossy().trim().parse::<i64>().ok())
            }
            value => Err(self.type_error(name, "?int", &value)),
        }
    }

    /// An `int|float|null` parameter.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a value that is not a number, a bool or a numeric
    /// string.
    pub fn number(
        &mut self,
        name: &str,
    ) -> Result<Option<php2rs_compatibility_tools::value::numeric::Number>, Error> {
        use php2rs_compatibility_tools::value::numeric::Number;

        match self.take(name) {
            Value::Null => Ok(None),
            Value::Int(i) => Ok(Some(Number::Int(i))),
            Value::Float(f) => Ok(Some(Number::Float(f))),
            Value::Bool(b) => Ok(Some(Number::Int(i64::from(b)))),
            Value::String(s) => {
                let text = s.to_string_lossy();
                let text = text.trim();
                if let Ok(i) = text.parse::<i64>() {
                    Ok(Some(Number::Int(i)))
                } else if let Ok(f) = text.parse::<f64>()
                    && f.is_finite()
                {
                    Ok(Some(Number::Float(f)))
                } else {
                    Err(self.type_error(name, "int|float|null", &Value::String(s)))
                }
            }
            value => Err(self.type_error(name, "int|float|null", &value)),
        }
    }

    /// A `?array` parameter.
    ///
    /// # Errors
    ///
    /// A `TypeError` for any other value.
    pub fn array(&mut self, name: &str) -> Result<Option<PhpArray>, Error> {
        match self.take(name) {
            Value::Null => Ok(None),
            Value::Array(array) => Ok(Some(array)),
            value => Err(self.type_error(name, "?array", &value)),
        }
    }

    /// The `?array $groups` parameter.
    ///
    /// # Errors
    ///
    /// A `TypeError` when it is not an array.
    pub fn groups(&mut self) -> Result<Option<Vec<String>>, Error> {
        Ok(self.array("groups")?.map(|groups| {
            groups
                .values()
                .map(|g| {
                    g.to_php_string()
                        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
                })
                .collect()
        }))
    }

    /// The `$groups` and `$payload` parameters.
    ///
    /// # Errors
    ///
    /// A `TypeError` when the groups are not an array.
    pub fn common(&mut self) -> Result<Common, Error> {
        Ok(Common {
            groups: self.groups()?,
            payload: self.take("payload"),
        })
    }

    /// The `?array $options` parameter that constraints no longer take:
    /// upstream's `InvalidArgumentException` when it is given.
    ///
    /// # Errors
    ///
    /// That exception, or a `TypeError` for a value that is not an array.
    pub fn no_options(&mut self, ty: &str) -> Result<(), Error> {
        match self.take("options") {
            Value::Null => Ok(()),
            Value::Array(_) => Err(Error::new(
                Class::InvalidArgument,
                format!(
                    "Passing an array of options to configure the \"{}\" constraint is no longer supported.",
                    self.signature.class
                ),
            )),
            value if ty.contains("string") && matches!(value, Value::String(_)) => Err(Error::new(
                Class::InvalidArgument,
                format!(
                    "Passing an array of options to configure the \"{}\" constraint is no longer supported.",
                    self.signature.class
                ),
            )),
            value => Err(self.type_error("options", ty, &value)),
        }
    }

    /// An `array|Constraint|null` parameter of a composite constraint:
    /// the values as given (`null` is none).
    pub fn nested(&mut self, name: &str) -> Vec<Nested> {
        nested(self.take(name))
    }

    /// A `?callable $normalizer` parameter.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a callable this port cannot call
    /// by name (only `'trim'` is known).
    pub fn normalizer(&mut self) -> Result<Option<crate::constraints::Normalizer>, Error> {
        match self.take("normalizer") {
            Value::Null => Ok(None),
            Value::String(name) if name.as_bytes() == b"trim" => {
                Ok(Some(crate::constraints::Normalizer::trim()))
            }
            callable if is_callable_object(&callable) => {
                Ok(Some(crate::constraints::Normalizer::new(move |value| {
                    call_object(&callable, &Value::String(value.clone()))
                })))
            }
            value => Err(Error::new(
                Class::InvalidArgument,
                format!(
                    "The \"normalizer\" option must be a valid callable (\"{}\" given).",
                    value.debug_type()
                ),
            )),
        }
    }
}

/// Whether a value is a closure, or an object with `__invoke()`.
pub(crate) fn is_callable_object(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.downcast_ref::<Closure>().is_some()
            || object
                .methods()
                .iter()
                .any(|method| method.eq_ignore_ascii_case("__invoke"))
    })
}

/// `$callable($argument)` for an [`is_callable_object`].
pub(crate) fn call_object(callable: &Value, argument: &Value) -> Result<Value, Error> {
    let arguments = std::slice::from_ref(argument);
    let Some(object) = callable.as_object() else {
        return Ok(Value::Null);
    };
    object
        .downcast_ref::<Closure>()
        .map_or_else(
            || {
                object
                    .call_method("__invoke", arguments)
                    .unwrap_or(Ok(Value::Null))
            },
            |closure| closure.call(arguments),
        )
        .map_err(Error::from)
}

/// The values of an `array|Constraint|null` argument, as given.
pub fn nested(value: Value) -> Vec<Nested> {
    match value {
        Value::Null => Vec::new(),
        Value::Array(array) => array.values().cloned().map(nested_one).collect(),
        other => vec![nested_one(other)],
    }
}

/// One nested value: a constraint, or another value.
pub fn nested_one(value: Value) -> Nested {
    match ConstraintObject::constraint_of(&value) {
        Some(Ok(constraint)) => Nested::Constraint(constraint),
        _ => Nested::Value(value),
    }
}

/// Builds a constraint from its bound arguments.
pub type Build = dyn Fn(&mut Bound) -> Result<ConstraintRef, Error> + Send + Sync;

/// A constraint class in the registry.
#[derive(Clone)]
pub struct Factory {
    pub signature: Signature,
    pub build: Arc<Build>,
}

impl std::fmt::Debug for Factory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Factory")
            .field("signature", &self.signature)
            .finish_non_exhaustive()
    }
}

static REGISTERED: LazyLock<RwLock<HashMap<String, Factory>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

/// Adds the constraint class `signature.class` (an application's own
/// constraint): `new` builds it with `build`.
pub fn register(
    signature: Signature,
    build: impl Fn(&mut Bound) -> Result<ConstraintRef, Error> + Send + Sync + 'static,
) {
    REGISTERED
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(
            signature
                .class
                .trim_start_matches('\\')
                .to_ascii_lowercase(),
            Factory {
                signature,
                build: Arc::new(build),
            },
        );
}

/// The names of the constructor's parameters of the constraint class
/// `class`.
pub(crate) fn parameter_names(class: &str) -> Option<Vec<String>> {
    factory(class).map_or_else(
        || object_constraint::parameter_names(class),
        |factory| {
            let names = factory.signature.parameters.iter();
            Some(names.map(|name| (*name).to_owned()).collect())
        },
    )
}

/// The factory of constraint class `class`.
pub fn factory(class: &str) -> Option<Factory> {
    let class = class.trim_start_matches('\\');
    if let Some(factory) = crate::constraints::factories::built_in(class) {
        return Some(factory);
    }
    REGISTERED
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&class.to_ascii_lowercase())
        .cloned()
}

/// Whether `class` is a constraint class the registry knows.
pub fn is_constraint_class(class: &str) -> bool {
    factory(class).is_some() || object_constraint::parameter_names(class).is_some()
}

/// `new $class(...$arguments)` for a constraint class.
///
/// # Errors
///
/// PHP's `Error` for a class the registry does not know, the binding
/// errors of [`Bound::bind`], and what the constructor throws.
pub fn new_constraint(class: &str, arguments: Arguments) -> Result<ConstraintRef, Error> {
    if let Some(constraint) = object_constraint::new_object(class, &arguments) {
        return constraint;
    }
    let factory = factory(class).ok_or_else(|| {
        php_error(
            "Error",
            format!("Class \"{}\" not found", class.trim_start_matches('\\')),
        )
    })?;
    let mut bound = Bound::bind(factory.signature, arguments)?;
    (factory.build)(&mut bound)
}
