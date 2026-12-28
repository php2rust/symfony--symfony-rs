//! Port of Symfony\Component\Validator\Constraints\Callback.php and
//! CallbackValidator.php: calls a closure, a static method or a method of
//! the validated object, which adds violations to the context.
//!
//! PHP calls the method by name. Here a program registers the body of
//! each method that a `Callback` may name with [`register_method`]; the
//! class table says which class declares the method and whether it is
//! static. A body gets the validated value (the object, for an instance
//! method), the context and the payload. A body gives its return value
//! ([`CallbackResult`]): `()` for a body that returns nothing, a `bool`, or
//! any PHP value.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Callback.php Constraints/CallbackValidator.php

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::reflection::{Binding, Visibility};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_type_info::class_table;

use crate::constraint::{Constraint, ConstraintBase, Target, Targets};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};

/// The body of a callback: `($object, $context, $payload)`.
pub type CallbackFn =
    dyn Fn(&Value, &mut ExecutionContext, &Value) -> Result<Value, Error> + Send + Sync;

/// A shared callback body.
pub type CallbackBody = Arc<CallbackFn>;

/// What the body of a callback returns, as a PHP value.
pub trait CallbackResult {
    /// The return value: `null` for `()`.
    fn into_value(self) -> Value;
}

impl CallbackResult for () {
    fn into_value(self) -> Value {
        Value::Null
    }
}

impl CallbackResult for bool {
    fn into_value(self) -> Value {
        Value::Bool(self)
    }
}

impl CallbackResult for Value {
    fn into_value(self) -> Value {
        self
    }
}

static METHODS: LazyLock<RwLock<HashMap<(String, String), CallbackBody>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

fn key(class: &str, method: &str) -> (String, String) {
    (
        class.trim_start_matches('\\').to_ascii_lowercase(),
        method.to_ascii_lowercase(),
    )
}

/// Registers the body of the method `class::method` that a `Callback`
/// names. An instance method gets the object as its first argument.
pub fn register_method<R: CallbackResult>(
    class: &str,
    method: &str,
    body: impl Fn(&Value, &mut ExecutionContext, &Value) -> Result<R, Error> + Send + Sync + 'static,
) {
    METHODS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(
            key(class, method),
            Arc::new(move |object, context, payload| {
                body(object, context, payload).map(CallbackResult::into_value)
            }),
        );
}

fn method_body(class: &str, method: &str) -> Option<CallbackBody> {
    METHODS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key(class, method))
        .cloned()
}

/// The `$callback` option.
#[derive(Clone)]
pub enum CallbackTarget {
    /// `null`.
    None,
    /// A method name of the validated object (or a function name).
    Method(String),
    /// `[$classOrObject, $method]`.
    Array(Value, String),
    /// A closure.
    Closure(CallbackBody),
}

impl fmt::Debug for CallbackTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => f.write_str("None"),
            Self::Method(method) => f.debug_tuple("Method").field(method).finish(),
            Self::Array(target, method) => {
                f.debug_tuple("Array").field(target).field(method).finish()
            }
            Self::Closure(_) => f.write_str("Closure"),
        }
    }
}

/// `==`: closures are equal when they are the same closure.
impl PartialEq for CallbackTarget {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::None, Self::None) => true,
            (Self::Method(a), Self::Method(b)) => a == b,
            (Self::Array(a, m), Self::Array(b, n)) => a == b && m == n,
            (Self::Closure(a), Self::Closure(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl CallbackTarget {
    /// A closure.
    pub fn closure<R: CallbackResult>(
        body: impl Fn(&Value, &mut ExecutionContext, &Value) -> Result<R, Error> + Send + Sync + 'static,
    ) -> Self {
        Self::Closure(Arc::new(move |object, context, payload| {
            body(object, context, payload).map(CallbackResult::into_value)
        }))
    }

    /// `[$class, $method]`.
    pub fn array(class: &str, method: &str) -> Self {
        Self::Array(Value::string(class), method.to_owned())
    }

    fn to_value(&self) -> Value {
        match self {
            // PHP keeps the Closure object, which has no value form here.
            Self::None | Self::Closure(_) => Value::Null,
            Self::Method(method) => Value::string(method.as_str()),
            Self::Array(target, method) => Value::Array(PhpArray::list([
                target.clone(),
                Value::string(method.as_str()),
            ])),
        }
    }
}

/// `Callback`.
#[derive(Debug, Clone, PartialEq)]
pub struct Callback {
    pub base: ConstraintBase,
    #[expect(clippy::struct_field_names, reason = "upstream's property")]
    pub callback: CallbackTarget,
    /// The message of the violation that a callback which returns `false`
    /// raises. Without it, the return value is ignored.
    pub message: Option<String>,
}

impl Callback {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Callback";

    pub const NOT_SATISFIED_ERROR: &'static str = "9f986b1b-4c81-4b33-ad55-3e2cae0ea562";

    const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::NOT_SATISFIED_ERROR, "NOT_SATISFIED_ERROR")];

    /// `new Callback($callback, $groups, $payload)`.
    pub fn new(callback: CallbackTarget, common: Common) -> Self {
        Self {
            base: ConstraintBase::new(common.groups, common.payload),
            callback,
            message: None,
        }
    }

    /// The `message:` argument of the constructor: the callback must then
    /// return a boolean.
    #[must_use]
    pub fn with_message(mut self, message: Option<String>) -> Self {
        self.message = message;
        self
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("callback", self.callback.to_value());
        properties.insert(
            "message",
            self.message.as_deref().map_or(Value::Null, Value::from),
        );
        properties
    }
}

impl ClassName for Callback {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Callback {
    fn get_targets(&self) -> Targets {
        Targets::List(vec![Target::Class, Target::Property])
    }

    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `CallbackValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CallbackValidator;

/// `json_encode($method)` of an array callable, an object shown as its
/// class.
fn json_callable(target: &Value, method: &str) -> String {
    let target = match target {
        Value::Object(object) => object.class().to_owned(),
        other => other
            .to_php_string()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
    };
    let quote = |s: &str| {
        let mut out = String::from("\"");
        for c in s.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '/' => out.push_str("\\/"),
                c => out.push(c),
            }
        }
        out.push('"');
        out
    };
    format!("[{},{}]", quote(&target), quote(method))
}

/// `is_callable([$classOrObject, $method])`: the body and whether the
/// method can be called that way.
fn array_callable(target: &Value, method: &str) -> Option<CallbackBody> {
    let (class, from_object) = match target {
        Value::Object(object) => (object.class().to_owned(), true),
        Value::String(name) => (name.to_string_lossy().into_owned(), false),
        _ => return None,
    };
    let entry = class_table::get(&class)?;
    let info = entry.info.get_method(method)?;
    if info.visibility != Visibility::Public {
        return None;
    }
    if !from_object && info.binding != Binding::Static {
        return None;
    }
    method_body(&info.class, &info.name)
}

impl ConstraintValidatorInterface for CallbackValidator {
    fn validate(
        &self,
        object: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Callback>(constraint)?;
        let payload = constraint.base.payload.clone();

        let returned = match &constraint.callback {
            CallbackTarget::Closure(body) => body(object, context, &payload)?,
            CallbackTarget::Array(target, method) => {
                let Some(body) = array_callable(target, method) else {
                    return Err(Error::new(
                        Class::ConstraintDefinition,
                        format!(
                            "{} targeted by Callback constraint is not a valid callable.",
                            json_callable(target, method)
                        ),
                    ));
                };
                body(object, context, &payload)?
            }
            CallbackTarget::Method(method) => {
                let Value::Object(instance) = object else {
                    if object.is_null() {
                        return Ok(());
                    }
                    return Err(Error::new(
                        Class::ConstraintDefinition,
                        format!(
                            "Method \"{method}\" targeted by Callback constraint does not exist in class \"{}\".",
                            object.debug_type()
                        ),
                    ));
                };
                let declared = class_table::get(instance.class())
                    .and_then(|entry| entry.info.get_method(method).cloned());
                let body = declared
                    .as_ref()
                    .and_then(|info| method_body(&info.class, &info.name));
                let Some(body) = body else {
                    return Err(Error::new(
                        Class::ConstraintDefinition,
                        format!(
                            "Method \"{method}\" targeted by Callback constraint does not exist in class \"{}\".",
                            php2rs_compatibility_tools::value::value::debug_class_name(
                                instance.class()
                            )
                        ),
                    ));
                };
                // A static method gets the object as its first argument; an
                // instance method is called on it. Both bodies take it first.
                body(object, context, &payload)?
            }
            CallbackTarget::None => {
                if object.is_null() {
                    return Ok(());
                }
                return Err(Error::new(
                    Class::ConstraintDefinition,
                    format!(
                        "Method \"\" targeted by Callback constraint does not exist in class \"{}\".",
                        object.debug_type()
                    ),
                ));
            }
        };

        let Some(message) = &constraint.message else {
            return Ok(());
        };

        let Value::Bool(satisfied) = returned else {
            let target = match (context.get_class_name(), context.get_property_name()) {
                (Some(class), Some(property)) => format!("{class}::${property}"),
                (Some(class), None) => class.to_owned(),
                (None, _) => context.get_property_path(""),
            };
            let target = if target.is_empty() || target == "0" {
                String::new()
            } else {
                format!(" on \"{target}\"")
            };
            return Err(Error::new(
                Class::ConstraintDefinition,
                format!(
                    "The callback targeted by the Callback constraint{target} must return a boolean when the \"message\" option is set, \"{}\" returned.",
                    returned.debug_type()
                ),
            ));
        };

        if !satisfied {
            context
                .build_violation(message.as_str())?
                .set_parameter("{{ value }}", format_value(object, Format::NONE))
                .set_code(Callback::NOT_SATISFIED_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
