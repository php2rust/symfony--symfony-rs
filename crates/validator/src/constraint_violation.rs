//! Port of Symfony\Component\Validator\ConstraintViolation.php: one
//! violation of a constraint, with its message, parameters, path and
//! invalid value.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator ConstraintViolation.php ConstraintViolationInterface.php

use php_value::{Object, PhpArray, PhpString, Thrown, Value, ops};

use crate::constraint::ConstraintRef;

/// A violation message: a string or a `\Stringable` object
/// (`string|\Stringable`).
#[derive(Debug, Clone)]
pub enum Message {
    String(PhpString),
    Stringable(Object),
}

impl Message {
    /// The message from a PHP value: a string or a `\Stringable` object;
    /// anything else is PHP's `TypeError`.
    pub fn from_value(value: Value) -> Result<Self, Thrown> {
        match value {
            Value::String(s) => Ok(Self::String(s)),
            Value::Object(object) if object.is_stringable() => Ok(Self::Stringable(object)),
            other => Err(Thrown::new(
                "TypeError",
                format!(
                    "Symfony\\Component\\Validator\\ConstraintViolation::__construct(): Argument #1 ($message) must be of type Stringable|string, {} given",
                    other.value_name()
                ),
                0,
            )),
        }
    }

    /// `(string) $message`.
    pub fn to_php_string(&self) -> PhpString {
        match self {
            Self::String(s) => s.clone(),
            Self::Stringable(object) => object.to_php_string().unwrap_or_default(),
        }
    }

    /// The message as a PHP value.
    pub fn to_value(&self) -> Value {
        match self {
            Self::String(s) => Value::String(s.clone()),
            Self::Stringable(object) => Value::Object(object.clone()),
        }
    }
}

/// Strings compare by value, objects by identity (`assertSame()`).
impl PartialEq for Message {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::String(a), Self::String(b)) => a == b,
            (Self::Stringable(a), Self::Stringable(b)) => php_value::value::same_object(a, b),
            _ => false,
        }
    }
}

impl From<&str> for Message {
    fn from(message: &str) -> Self {
        Self::String(PhpString::from(message))
    }
}

impl From<PhpString> for Message {
    fn from(message: PhpString) -> Self {
        Self::String(message)
    }
}

/// `ConstraintViolation`.
#[derive(Debug, Clone)]
pub struct ConstraintViolation {
    message: Message,
    message_template: Option<PhpString>,
    parameters: PhpArray,
    root: Value,
    property_path: Option<String>,
    invalid_value: Value,
    plural: Option<i64>,
    code: Option<String>,
    constraint: Option<ConstraintRef>,
    cause: Value,
}

impl ConstraintViolation {
    /// `new ConstraintViolation($message, $messageTemplate, $parameters,
    /// $root, $propertyPath, $invalidValue)`; the optional arguments are
    /// set with the `with_*` methods.
    pub fn new(
        message: impl Into<Message>,
        message_template: Option<PhpString>,
        parameters: PhpArray,
        root: Value,
        property_path: Option<String>,
        invalid_value: Value,
    ) -> Self {
        Self {
            message: message.into(),
            message_template,
            parameters,
            root,
            property_path,
            invalid_value,
            plural: None,
            code: None,
            constraint: None,
            cause: Value::Null,
        }
    }

    /// The `$plural` argument.
    #[must_use]
    pub const fn with_plural(mut self, plural: Option<i64>) -> Self {
        self.plural = plural;
        self
    }

    /// The `$code` argument.
    #[must_use]
    pub fn with_code(mut self, code: Option<String>) -> Self {
        self.code = code;
        self
    }

    /// The `$constraint` argument.
    #[must_use]
    pub fn with_constraint(mut self, constraint: Option<ConstraintRef>) -> Self {
        self.constraint = constraint;
        self
    }

    /// The `$cause` argument.
    #[must_use]
    pub fn with_cause(mut self, cause: Value) -> Self {
        self.cause = cause;
        self
    }

    /// `__toString()`.
    pub fn to_php_string(&self) -> Result<PhpString, Thrown> {
        let mut class: Vec<u8> = match &self.root {
            Value::Object(object) => format!("Object({})", object.class()).into_bytes(),
            Value::Array(_) => b"Array".to_vec(),
            root => ops::to_string(root)?.as_bytes().to_vec(),
        };
        let property_path = self.property_path.as_deref().unwrap_or_default();
        if !property_path.is_empty() && !property_path.starts_with('[') && !class.is_empty() {
            class.push(b'.');
        }
        class.extend_from_slice(property_path.as_bytes());
        class.extend_from_slice(b":\n    ");
        class.extend_from_slice(self.message.to_php_string().as_bytes());
        if let Some(code) = self.code.as_deref().filter(|code| !code.is_empty()) {
            class.extend_from_slice(format!(" (code {code})").as_bytes());
        }
        Ok(PhpString::from(class))
    }

    /// `getMessageTemplate()`.
    pub fn get_message_template(&self) -> PhpString {
        self.message_template.clone().unwrap_or_default()
    }

    /// `getParameters()`.
    pub const fn get_parameters(&self) -> &PhpArray {
        &self.parameters
    }

    /// `getPlural()`.
    pub const fn get_plural(&self) -> Option<i64> {
        self.plural
    }

    /// `getMessage()`.
    pub const fn get_message(&self) -> &Message {
        &self.message
    }

    /// `getRoot()`.
    pub const fn get_root(&self) -> &Value {
        &self.root
    }

    /// `getPropertyPath()`.
    pub fn get_property_path(&self) -> &str {
        self.property_path.as_deref().unwrap_or_default()
    }

    /// `getInvalidValue()`.
    pub const fn get_invalid_value(&self) -> &Value {
        &self.invalid_value
    }

    /// `getConstraint()`.
    pub const fn get_constraint(&self) -> Option<&ConstraintRef> {
        self.constraint.as_ref()
    }

    /// `getCause()`.
    pub const fn get_cause(&self) -> &Value {
        &self.cause
    }

    /// `getCode()`.
    pub fn get_code(&self) -> Option<&str> {
        self.code.as_deref()
    }
}

/// `==`: every property equal, constraints compared with `==`.
impl PartialEq for ConstraintViolation {
    fn eq(&self, other: &Self) -> bool {
        self.message == other.message
            && self.message_template == other.message_template
            // PHP's `==` on arrays: the same pairs, in any order
            && php_value::compare::loose_equals(
                &Value::Array(self.parameters.clone()),
                &Value::Array(other.parameters.clone()),
            )
            && self.root == other.root
            && self.property_path == other.property_path
            && self.invalid_value == other.invalid_value
            && self.plural == other.plural
            && self.code == other.code
            && match (&self.constraint, &other.constraint) {
                (Some(a), Some(b)) => a.constraint_eq(&**b),
                (None, None) => true,
                _ => false,
            }
            && self.cause == other.cause
    }
}
