//! Port of Symfony\Component\Validator\Constraints\Choice.php and
//! ChoiceValidator.php: the value (or each value, with `multiple`) is one
//! of the `choices`, or of the array a `callback` returns.
//!
//! PHP calls the callback by name. Here a program registers the body of
//! each function ([`register_function`]) and method
//! ([`register_method`]) that a `Choice` may name; the class table says
//! which class declares a method, whether it is public and whether it is
//! static, as PHP's `is_callable()` checks.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Choice.php Constraints/ChoiceValidator.php

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::reflection::{Binding, Visibility};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_type_info::class_table;

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{
    ConstraintValidatorInterface, Format, format_value, format_values,
};
use crate::constraints::count::php_count;
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};

/// The body of a choices callback: it gets `$this` (`null` for a function
/// or a static method) and returns the choices.
pub type ChoicesFn = dyn Fn(&Value) -> Result<Value, Error> + Send + Sync;

/// A shared choices callback body.
pub type ChoicesBody = Arc<ChoicesFn>;

static FUNCTIONS: LazyLock<RwLock<HashMap<String, ChoicesBody>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

static METHODS: LazyLock<RwLock<HashMap<(String, String), ChoicesBody>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

fn method_key(class: &str, method: &str) -> (String, String) {
    (
        class.trim_start_matches('\\').to_ascii_lowercase(),
        method.to_ascii_lowercase(),
    )
}

/// Registers the body of the function `name` that a `Choice` callback
/// names.
pub fn register_function(
    name: &str,
    body: impl Fn(&Value) -> Result<Value, Error> + Send + Sync + 'static,
) {
    FUNCTIONS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(
            name.trim_start_matches('\\').to_ascii_lowercase(),
            Arc::new(body),
        );
}

/// Registers the body of the method `class::method` that a `Choice`
/// callback names. An instance method gets the object as `$this`.
pub fn register_method(
    class: &str,
    method: &str,
    body: impl Fn(&Value) -> Result<Value, Error> + Send + Sync + 'static,
) {
    METHODS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(method_key(class, method), Arc::new(body));
}

/// `$callback`: what a `Choice` calls for its choices.
#[derive(Clone, Default)]
pub enum ChoiceCallback {
    /// `null`.
    #[default]
    None,
    /// A method name of the validated object or class, or a function name
    /// (`Class::method` included).
    Name(String),
    /// `[$classOrObject, $method]`.
    Array(Value, String),
    /// A closure.
    Closure(ChoicesBody),
}

impl ChoiceCallback {
    /// A closure that returns the choices.
    pub fn closure(body: impl Fn() -> Result<Value, Error> + Send + Sync + 'static) -> Self {
        Self::Closure(Arc::new(move |_| body()))
    }

    /// `[$class, $method]`.
    pub fn array(class: &str, method: &str) -> Self {
        Self::Array(Value::from(class), method.to_owned())
    }

    /// `(bool) $constraint->callback`.
    fn is_truthy(&self) -> bool {
        match self {
            Self::None => false,
            Self::Name(name) => !name.is_empty() && name != "0",
            Self::Array(..) | Self::Closure(_) => true,
        }
    }

    /// The value PHP holds: a string, an array or a `\Closure`.
    fn to_value(&self) -> Value {
        match self {
            Self::None => Value::Null,
            Self::Name(name) => Value::from(name.as_str()),
            Self::Array(target, method) => Value::Array(
                [(0_i64, target.clone()), (1, Value::from(method.as_str()))]
                    .into_iter()
                    .collect(),
            ),
            Self::Closure(body) => {
                let body = body.clone();
                Closure::object(move |_| body(&Value::Null).unwrap_or_default())
            }
        }
    }
}

impl fmt::Debug for ChoiceCallback {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => f.write_str("None"),
            Self::Name(name) => f.debug_tuple("Name").field(name).finish(),
            Self::Array(target, method) => {
                f.debug_tuple("Array").field(target).field(method).finish()
            }
            Self::Closure(_) => f.write_str("Closure"),
        }
    }
}

/// `==`: closures are equal when they are the same closure.
impl PartialEq for ChoiceCallback {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::None, Self::None) => true,
            (Self::Name(a), Self::Name(b)) => a == b,
            (Self::Array(a, m), Self::Array(b, n)) => a.identical(b) && m == n,
            (Self::Closure(a), Self::Closure(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// The named arguments of `new Choice(...)`.
#[derive(Debug, Clone, Default)]
pub struct ChoiceOptions {
    pub choices: Option<PhpArray>,
    pub callback: ChoiceCallback,
    pub multiple: Option<bool>,
    pub strict: Option<bool>,
    pub min: Option<i64>,
    pub max: Option<i64>,
    pub message: Option<String>,
    pub multiple_message: Option<String>,
    pub min_message: Option<String>,
    pub max_message: Option<String>,
    pub common: Common,
    pub r#match: Option<bool>,
}

/// `Choice`.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's public $multiple, $strict and $match properties"
)]
pub struct Choice {
    pub base: ConstraintBase,
    pub choices: Option<PhpArray>,
    pub callback: ChoiceCallback,
    pub multiple: bool,
    pub strict: bool,
    pub min: Option<i64>,
    pub max: Option<i64>,
    pub message: String,
    pub multiple_message: String,
    pub min_message: String,
    pub max_message: String,
    pub r#match: bool,
}

impl Choice {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Choice";
    pub const NO_SUCH_CHOICE_ERROR: &'static str = "8e179f1b-97aa-4560-a02f-2a8b42e49df7";
    pub const TOO_FEW_ERROR: &'static str = "11edd7eb-5872-4b6e-9f12-89923999fd0e";
    pub const TOO_MANY_ERROR: &'static str = "9bd98e49-211c-433f-8630-fd1c2d0f08c3";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::NO_SUCH_CHOICE_ERROR, "NO_SUCH_CHOICE_ERROR"),
        (Self::TOO_FEW_ERROR, "TOO_FEW_ERROR"),
        (Self::TOO_MANY_ERROR, "TOO_MANY_ERROR"),
    ];

    /// `new Choice(...)` with named arguments (the `$options` array is no
    /// longer supported upstream).
    pub fn new(options: ChoiceOptions) -> Self {
        Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            choices: options.choices,
            callback: options.callback,
            multiple: options.multiple.unwrap_or(false),
            strict: options.strict.unwrap_or(true),
            min: options.min,
            max: options.max,
            message: options
                .message
                .unwrap_or_else(|| "The value you selected is not a valid choice.".to_owned()),
            multiple_message: options
                .multiple_message
                .unwrap_or_else(|| "One or more of the given values is invalid.".to_owned()),
            min_message: options.min_message.unwrap_or_else(|| {
                "You must select at least {{ limit }} choice.|You must select at least {{ limit }} choices.".to_owned()
            }),
            max_message: options.max_message.unwrap_or_else(|| {
                "You must select at most {{ limit }} choice.|You must select at most {{ limit }} choices.".to_owned()
            }),
            r#match: options.r#match.unwrap_or(true),
        }
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let int = |value: Option<i64>| value.map_or(Value::Null, Value::Int);
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert(
            "choices",
            self.choices.clone().map_or(Value::Null, Value::Array),
        );
        properties.insert("callback", self.callback.to_value());
        properties.insert("multiple", Value::Bool(self.multiple));
        properties.insert("strict", Value::Bool(self.strict));
        properties.insert("min", int(self.min));
        properties.insert("max", int(self.max));
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert(
            "multipleMessage",
            Value::from(self.multiple_message.as_str()),
        );
        properties.insert("minMessage", Value::from(self.min_message.as_str()));
        properties.insert("maxMessage", Value::from(self.max_message.as_str()));
        properties.insert("match", Value::Bool(self.r#match));
        properties
    }
}

impl ClassName for Choice {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Choice {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `is_callable([$classOrObject, $method])`: the body, called with
/// `$this` (the object for an instance method).
fn method_callable(target: &Value, method: &str) -> Option<(ChoicesBody, Value)> {
    let (class, object) = match target {
        Value::Object(object) => (object.class().to_owned(), Some(target)),
        Value::String(name) => (name.to_string_lossy().into_owned(), None),
        _ => return None,
    };
    let entry = class_table::get(&class)?;
    let info = entry.info.get_method(method)?;
    if info.visibility != Visibility::Public {
        return None;
    }
    let this = match (info.binding, object) {
        (Binding::Static, _) => Value::Null,
        (Binding::Instance, Some(object)) => object.clone(),
        (Binding::Instance, None) => return None,
    };
    let body = METHODS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&method_key(&info.class, &info.name))
        .cloned()?;
    Some((body, this))
}

/// `is_callable($name)` of a string: a function, or `Class::method` of a
/// static method.
fn name_callable(name: &str) -> Option<(ChoicesBody, Value)> {
    if let Some((class, method)) = name.split_once("::") {
        return method_callable(&Value::from(class), method).filter(|(_, this)| this.is_null());
    }
    let body = FUNCTIONS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&name.trim_start_matches('\\').to_ascii_lowercase())
        .cloned()?;
    Some((body, Value::Null))
}

/// The first of `[$object, $callback]`, `[$className, $callback]` and
/// `$callback` that is callable.
fn resolve(callback: &ChoiceCallback, context: &ExecutionContext) -> Option<(ChoicesBody, Value)> {
    if let ChoiceCallback::Name(name) = callback {
        let object = context
            .get_object()
            .map(|object| Value::Object(object.clone()));
        if let Some(found) = object.and_then(|object| method_callable(&object, name)) {
            return Some(found);
        }
        let class = context.get_class_name().map(Value::from);
        if let Some(found) = class.and_then(|class| method_callable(&class, name)) {
            return Some(found);
        }
    }
    match callback {
        ChoiceCallback::None => None,
        ChoiceCallback::Name(name) => name_callable(name),
        ChoiceCallback::Array(target, method) => method_callable(target, method),
        ChoiceCallback::Closure(body) => Some((body.clone(), Value::Null)),
    }
}

/// `\in_array($value, $choices, true)`.
fn in_array(value: &Value, choices: &PhpArray) -> bool {
    choices.iter().any(|(_, choice)| choice.identical(value))
}

/// `ChoiceValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ChoiceValidator;

impl ConstraintValidatorInterface for ChoiceValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Choice>(constraint)?;

        if constraint.choices.is_none() && !constraint.callback.is_truthy() {
            return Err(Error::new(
                Class::ConstraintDefinition,
                "Either \"choices\" or \"callback\" must be specified on constraint Choice.",
            ));
        }

        if value.is_null() {
            return Ok(());
        }

        if constraint.multiple && !matches!(value, Value::Array(_)) {
            return Err(Error::unexpected_value(value, "array"));
        }

        let choices = if constraint.callback.is_truthy() {
            let Some((body, this)) = resolve(&constraint.callback, context) else {
                return Err(Error::new(
                    Class::ConstraintDefinition,
                    "The Choice constraint expects a valid callback.",
                ));
            };
            match body(&this)? {
                Value::Array(choices) => choices,
                other => {
                    let callback = format_value(&constraint.callback.to_value(), Format::NONE);
                    return Err(Error::new(
                        Class::ConstraintDefinition,
                        format!(
                            "The Choice constraint callback \"{}\" is expected to return an array, but returned \"{}\".",
                            callback.to_string_lossy().trim_matches('"'),
                            other.debug_type()
                        ),
                    ));
                }
            }
        } else {
            constraint.choices.clone().unwrap_or_default()
        };

        if !constraint.strict {
            return Err(Error::new(
                Class::Runtime,
                "The \"strict\" option of the Choice constraint should not be used.",
            ));
        }

        let choice_values: Vec<Value> = choices.iter().map(|(_, choice)| choice.clone()).collect();

        if constraint.multiple {
            let Value::Array(values) = value else {
                return Ok(());
            };
            for (_, element) in values.iter() {
                if constraint.r#match ^ in_array(element, &choices) {
                    context
                        .build_violation(constraint.multiple_message.as_str())?
                        .set_parameter("{{ value }}", format_value(element, Format::NONE))
                        .set_parameter("{{ choices }}", format_values(&choice_values, Format::NONE))
                        .set_code(Choice::NO_SUCH_CHOICE_ERROR)
                        .set_invalid_value(element.clone())
                        .add_violation()?;
                    return Ok(());
                }
            }

            let count = php_count(value)?.unwrap_or_default();

            if let Some(min) = constraint.min
                && count < min
            {
                context
                    .build_violation(constraint.min_message.as_str())?
                    .set_parameter("{{ limit }}", Value::Int(min))
                    .set_plural(min)
                    .set_code(Choice::TOO_FEW_ERROR)
                    .add_violation()?;
                return Ok(());
            }

            if let Some(max) = constraint.max
                && count > max
            {
                context
                    .build_violation(constraint.max_message.as_str())?
                    .set_parameter("{{ limit }}", Value::Int(max))
                    .set_plural(max)
                    .set_code(Choice::TOO_MANY_ERROR)
                    .add_violation()?;
            }
        } else if constraint.r#match ^ in_array(value, &choices) {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter("{{ value }}", format_value(value, Format::NONE))
                .set_parameter("{{ choices }}", format_values(&choice_values, Format::NONE))
                .set_code(Choice::NO_SUCH_CHOICE_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
