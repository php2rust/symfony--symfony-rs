//! Port of Symfony\Component\DependencyInjection\Attribute\Autowire.php:
//! tells a parameter how to be autowired.
//!
//! Upstream: symfony/dependency-injection Attribute/Autowire.php

use php_value::{PhpArray, Value};
use symfony_expression_language::Expression;

use super::{arg, non_null_arg, object, string_arg};
use crate::class_metadata::AttributeMetadata;
use crate::exception::{Error, Result};
use crate::reference::Reference;

/// The parameters of `Autowire::__construct()`; use only one of the
/// first five.
#[derive(Debug, Clone)]
pub struct Arguments {
    /// `string|array|ArgumentInterface|null $value`.
    pub value: Option<Value>,
    /// `?string $service`.
    pub service: Option<String>,
    /// `?string $expression`.
    pub expression: Option<String>,
    /// `?string $env`.
    pub env: Option<String>,
    /// `?string $param`.
    pub param: Option<String>,
    /// `bool|string|array $lazy = false`.
    pub lazy: Value,
}

impl Default for Arguments {
    fn default() -> Self {
        Self {
            value: None,
            service: None,
            expression: None,
            env: None,
            param: None,
            lazy: Value::Bool(false),
        }
    }
}

impl Arguments {
    /// The arguments of a recorded `#[Autowire(...)]`.
    pub fn from_attribute(attribute: &AttributeMetadata) -> Self {
        Self {
            value: non_null_arg(attribute, 0, "value"),
            service: string_arg(attribute, 1, "service"),
            expression: string_arg(attribute, 2, "expression"),
            env: string_arg(attribute, 3, "env"),
            param: string_arg(attribute, 4, "param"),
            lazy: arg(attribute, 5, "lazy").unwrap_or(Value::Bool(false)),
        }
    }
}

/// `is_string($lazy) ? [$lazy] : $lazy`.
pub(crate) fn normalize_lazy(lazy: Value) -> Value {
    match lazy {
        Value::String(s) => Value::Array(PhpArray::list([Value::String(s)])),
        Value::Null => Value::Bool(false),
        lazy => lazy,
    }
}

/// An object of `class` (`Autowire` or a subclass) with its `value`
/// and `lazy` properties.
pub(crate) fn with_value(class: &str, value: Value, lazy: Value) -> Value {
    let mut properties = PhpArray::new();
    properties.insert("value", value);
    properties.insert("lazy", lazy);
    object(class, properties)
}

/// `new Autowire(...)`, or `Autowire::__construct()` called by the
/// subclass `class`.
pub fn new(class: &str, arguments: Arguments) -> Result<Value> {
    let Arguments {
        mut value,
        mut service,
        mut expression,
        env,
        param,
        lazy,
    } = arguments;
    let lazy = normalize_lazy(lazy);

    if lazy.is_truthy() {
        if expression.is_some() || env.is_some() || param.is_some() {
            return Err(Error::logic(
                "#[Autowire] attribute cannot be $lazy and use $expression, $env, or $param.",
            ));
        }
        if value.is_some() && service.is_some() {
            return Err(Error::logic(
                "#[Autowire] attribute cannot declare $value and $service at the same time.",
            ));
        }
    } else if 1
        != [
            value.is_some(),
            service.is_some(),
            expression.is_some(),
            env.is_some(),
            param.is_some(),
        ]
        .iter()
        .filter(|b| **b)
        .count()
    {
        return Err(Error::logic(
            "#[Autowire] attribute must declare exactly one of $service, $expression, $env, $param or $value.",
        ));
    }

    if let Some(Value::String(s)) = &value {
        let s = s.to_string_lossy().into_owned();
        if let Some(rest) = s.strip_prefix("@@") {
            value = Some(Value::from(format!("@{rest}")));
        } else if let Some(rest) = s.strip_prefix("@=") {
            expression = Some(rest.to_string());
        } else if let Some(rest) = s.strip_prefix('@') {
            service = Some(rest.to_string());
        }
    }

    let value = if let Some(service) = service {
        Value::from(Reference::new(service))
    } else if let Some(expression) = expression {
        Expression::object(expression)
    } else if let Some(env) = env {
        Value::from(format!("%env({env})%"))
    } else if let Some(param) = param {
        Value::from(format!("%{param}%"))
    } else {
        value.unwrap_or(Value::Null)
    };

    Ok(with_value(class, value, lazy))
}

/// `$attribute->value` of an `#[Autowire]` object for the passes that
/// autowire with it. An expression is refused: this port does not
/// evaluate `Expression` values yet.
pub fn value_of(attribute: &Value) -> Result<Value> {
    let value = super::property(attribute, "value");
    if let Some(expression) = Expression::of(&value) {
        return Err(Error::logic(format!(
            "Cannot use the expression \"{}\" of a #[Autowire] attribute: this port has no ExpressionLanguage.",
            expression.as_php_string().to_string_lossy()
        )));
    }
    Ok(value)
}
