//! Port of Symfony\Component\Validator\Constraints\Callback.php and
//! CallbackValidator.php: calls a closure, a static method or a method of
//! the validated object, which adds violations to the context.
//!
//! PHP calls the method by name. Here a program registers the body of
//! each method that a `Callback` may name with [`register_method`]; the
//! class table says which class declares the method and whether it is
//! static. A body gets the validated value (the object, for an instance
//! method), the context and the payload.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Callback.php Constraints/CallbackValidator.php

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php_value::reflection::{Binding, Visibility};
use php_value::{PhpArray, Value};
use symfony_type_info::class_table;

use crate::constraint::{Constraint, ConstraintBase, Target, Targets};
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};

/// The body of a callback: `($object, $context, $payload)`.
pub type CallbackFn =
    dyn Fn(&Value, &mut ExecutionContext, &Value) -> Result<(), Error> + Send + Sync;

/// A shared callback body.
pub type CallbackBody = Arc<CallbackFn>;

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
pub fn register_method(
    class: &str,
    method: &str,
    body: impl Fn(&Value, &mut ExecutionContext, &Value) -> Result<(), Error> + Send + Sync + 'static,
) {
    METHODS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(key(class, method), Arc::new(body));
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
    pub fn closure(
        body: impl Fn(&Value, &mut ExecutionContext, &Value) -> Result<(), Error>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        Self::Closure(Arc::new(body))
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
    pub callback: CallbackTarget,
}

impl Callback {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Callback";

    /// `new Callback($callback, $groups, $payload)`.
    pub fn new(callback: CallbackTarget, common: Common) -> Self {
        Self {
            base: ConstraintBase::new(common.groups, common.payload),
            callback,
        }
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("callback", self.callback.to_value());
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

        match &constraint.callback {
            CallbackTarget::Closure(body) => body(object, context, &payload),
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
                body(object, context, &payload)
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
                            php_value::value::debug_class_name(instance.class())
                        ),
                    ));
                };
                // A static method gets the object as its first argument; an
                // instance method is called on it. Both bodies take it first.
                body(object, context, &payload)
            }
            CallbackTarget::None => {
                if object.is_null() {
                    Ok(())
                } else {
                    Err(Error::new(
                        Class::ConstraintDefinition,
                        format!(
                            "Method \"\" targeted by Callback constraint does not exist in class \"{}\".",
                            object.debug_type()
                        ),
                    ))
                }
            }
        }
    }
}
