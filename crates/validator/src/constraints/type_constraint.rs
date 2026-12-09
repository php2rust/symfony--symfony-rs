//! Port of Symfony\Component\Validator\Constraints\Type.php and
//! TypeValidator.php: the value is of one of the given types (a PHP type
//! name, a `ctype_*` class or a class name).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Type.php Constraints/TypeValidator.php

use php_value::numeric::is_numeric;
use php_value::object::is_instance;
use php_value::{PhpArray, Thrown, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};

/// `string|array $type`: one type or a list of types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeNames {
    One(String),
    Many(Vec<String>),
}

impl TypeNames {
    /// `(array) $constraint->type`.
    pub fn as_slice(&self) -> &[String] {
        match self {
            Self::One(name) => std::slice::from_ref(name),
            Self::Many(names) => names,
        }
    }

    fn to_value(&self) -> Value {
        match self {
            Self::One(name) => Value::from(name.as_str()),
            Self::Many(names) => Value::Array(
                (0_i64..)
                    .zip(names.iter().map(|name| Value::from(name.as_str())))
                    .collect(),
            ),
        }
    }
}

impl From<&str> for TypeNames {
    fn from(name: &str) -> Self {
        Self::One(name.to_owned())
    }
}

impl<const N: usize> From<[&str; N]> for TypeNames {
    fn from(names: [&str; N]) -> Self {
        Self::Many(names.iter().map(|&name| name.to_owned()).collect())
    }
}

/// `Type`.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_field_names,
    reason = "upstream's public $type property"
)]
pub struct Type {
    pub base: ConstraintBase,
    pub message: String,
    pub r#type: TypeNames,
}

impl Type {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Type";
    pub const INVALID_TYPE_ERROR: &'static str = "ba785a8c-82cb-4283-967c-3cf342181b40";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::INVALID_TYPE_ERROR, "INVALID_TYPE_ERROR")];

    /// `new Type($type, $message, $groups, $payload)`.
    pub fn new(
        r#type: Option<TypeNames>,
        message: Option<String>,
        common: Common,
    ) -> Result<Self, Error> {
        let Some(r#type) = r#type else {
            return Err(Error::new(
                Class::MissingOptions(vec!["type".to_owned()]),
                format!(
                    "The options \"type\" must be set for constraint \"{}\".",
                    Self::CLASS
                ),
            ));
        };
        Ok(Self {
            base: ConstraintBase::new(common.groups, common.payload),
            message: message
                .unwrap_or_else(|| "This value should be of type {{ type }}.".to_owned()),
            r#type,
        })
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("type", self.r#type.to_value());
        properties
    }
}

impl ClassName for Type {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Type {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// The bytes `ctype_*()` tests: a string as it is, an int from -128 to
/// 255 as one character (negative ones plus 256), another int as its
/// decimal digits; `None` for any other value.
fn ctype_bytes(value: &Value) -> Option<Vec<u8>> {
    match value {
        Value::String(s) => Some(s.as_bytes().to_vec()),
        Value::Int(i @ -128..=255) => u8::try_from((i + 256) % 256).ok().map(|b| vec![b]),
        Value::Int(i) => Some(i.to_string().into_bytes()),
        _ => None,
    }
}

/// `ctype_*($value)`: every byte matches, and there is at least one.
fn ctype(value: &Value, matches: fn(u8) -> bool) -> bool {
    ctype_bytes(value).is_some_and(|bytes| !bytes.is_empty() && bytes.into_iter().all(matches))
}

/// `is_callable($value)` for an object (a `\Closure` or an object with
/// `__invoke()`). Strings and arrays name functions and methods that only
/// PHP's function table knows, so they are refused.
fn is_callable(value: &Value) -> Result<bool, Error> {
    match value {
        Value::Object(object) => Ok(object.instance_of("Closure")
            || object
                .class_info()
                .is_some_and(|info| info.has_method("__invoke"))),
        Value::String(_) | Value::Array(_) => Err(Error::php(Thrown::new(
            "Unsupported",
            "Type: is_callable() of a string or an array is not supported by this port",
            0,
        ))),
        _ => Ok(false),
    }
}

/// The check `VALIDATION_FUNCTIONS[$type]` names, `None` when `type` is
/// not one of them.
fn check(type_name: &str, value: &Value) -> Result<Option<bool>, Error> {
    let is_float = |f: fn(f64) -> bool| matches!(value, Value::Float(x) if f(*x));
    let array = |f: fn(&PhpArray) -> bool| matches!(value, Value::Array(a) if f(a));
    Ok(Some(match type_name {
        "bool" | "boolean" => matches!(value, Value::Bool(_)),
        "int" | "integer" | "long" => matches!(value, Value::Int(_)),
        "float" | "double" | "real" => matches!(value, Value::Float(_)),
        "number" => matches!(value, Value::Int(_)) || is_float(|x| !x.is_nan()),
        "finite-float" => is_float(f64::is_finite),
        "finite-number" => matches!(value, Value::Int(_)) || is_float(f64::is_finite),
        "numeric" => match value {
            Value::Int(_) | Value::Float(_) => true,
            Value::String(s) => is_numeric(s.as_bytes()),
            _ => false,
        },
        "string" => matches!(value, Value::String(_)),
        "scalar" => matches!(
            value,
            Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
        ),
        "array" => matches!(value, Value::Array(_)),
        "list" => array(PhpArray::is_list),
        "associative_array" => array(|a| !a.is_list()),
        "iterable" => match value {
            Value::Array(_) => true,
            Value::Object(object) => object.instance_of("Traversable"),
            _ => false,
        },
        "countable" => match value {
            Value::Array(_) => true,
            Value::Object(object) => object.instance_of("Countable"),
            _ => false,
        },
        "callable" => is_callable(value)?,
        "object" => matches!(value, Value::Object(_)),
        "resource" => matches!(value, Value::Resource(_)),
        "null" => value.is_null(),
        "alnum" => ctype(value, |b| b.is_ascii_alphanumeric()),
        "alpha" => ctype(value, |b| b.is_ascii_alphabetic()),
        "cntrl" => ctype(value, |b| b.is_ascii_control()),
        "digit" => ctype(value, |b| b.is_ascii_digit()),
        "graph" => ctype(value, |b| b.is_ascii_graphic()),
        "lower" => ctype(value, |b| b.is_ascii_lowercase()),
        "print" => ctype(value, |b| b == b' ' || b.is_ascii_graphic()),
        "punct" => ctype(value, |b| b.is_ascii_punctuation()),
        "space" => ctype(value, |b| {
            matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
        }),
        "upper" => ctype(value, |b| b.is_ascii_uppercase()),
        "xdigit" => ctype(value, |b| b.is_ascii_hexdigit()),
        _ => return Ok(None),
    }))
}

/// `TypeValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct TypeValidator;

impl ConstraintValidatorInterface for TypeValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Type>(constraint)?;

        if value.is_null() {
            return Ok(());
        }

        let types = constraint.r#type.as_slice();

        for type_name in types {
            if check(&type_name.to_ascii_lowercase(), value)? == Some(true) {
                return Ok(());
            }

            if let Value::Object(object) = value
                && is_instance(&**object, type_name)
            {
                return Ok(());
            }
        }

        context
            .build_violation(constraint.message.as_str())?
            .set_parameter("{{ value }}", format_value(value, Format::NONE))
            .set_parameter("{{ type }}", types.join("|").as_str())
            .set_code(Type::INVALID_TYPE_ERROR)
            .add_violation()?;
        Ok(())
    }
}
