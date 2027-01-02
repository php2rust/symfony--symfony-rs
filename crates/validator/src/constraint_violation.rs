//! Port of Symfony\Component\Validator\ConstraintViolation.php: one
//! violation of a constraint, with its message, parameters, path and
//! invalid value.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator ConstraintViolation.php ConstraintViolationInterface.php

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpString, Thrown, Value, ops};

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
            (Self::Stringable(a), Self::Stringable(b)) => {
                php2rs_compatibility_tools::value::value::same_object(a, b)
            }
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

    /// The violation with another `$root`.
    #[must_use]
    pub fn with_root(mut self, root: Value) -> Self {
        self.root = root;
        self
    }

    /// The violation with another `$invalidValue`.
    #[must_use]
    pub fn with_invalid_value(mut self, invalid_value: Value) -> Self {
        self.invalid_value = invalid_value;
        self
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
            && php2rs_compatibility_tools::value::compare::loose_equals(
                &Value::Array(self.parameters.clone()),
                &Value::Array(other.parameters.clone()),
            )
            && self.root == other.root
            && self.property_path == other.property_path
            // `assertEquals()`: a `\Stringable` object equals its string,
            // and objects compare by their properties
            && (self.invalid_value == other.invalid_value
                || php2rs_compatibility_tools::value::compare::loose_equals(&self.invalid_value, &other.invalid_value))
            && self.plural == other.plural
            && self.code == other.code
            && match (&self.constraint, &other.constraint) {
                (Some(a), Some(b)) => a.constraint_eq(&**b),
                (None, None) => true,
                _ => false,
            }
            // `assertEquals()` compares objects by their properties
            && (self.cause == other.cause
                || php2rs_compatibility_tools::value::compare::loose_equals(&self.cause, &other.cause))
    }
}

/// `ConstraintViolation::class`.
pub const CLASS: &str = "Symfony\\Component\\Validator\\ConstraintViolation";

/// A violation as a PHP object (the cause of a form error, for example):
/// its getters, and [`ViolationObject::of`] gives it back.
#[derive(Debug, Clone)]
pub struct ViolationObject(pub crate::constraint_violation_list::ViolationRef);

impl ViolationObject {
    /// The violation as a PHP value.
    pub fn value(violation: crate::constraint_violation_list::ViolationRef) -> Value {
        Value::new_object(Self(violation))
    }

    /// The violation a PHP value holds ([`ViolationObject::value`]).
    pub fn of(value: &Value) -> Option<crate::constraint_violation_list::ViolationRef> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| std::sync::Arc::clone(&object.0))
    }
}

impl ViolationObject {
    /// `new ConstraintViolation(...$arguments)`.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a message that is no text, and what the methods of
    /// an application's constraint throw.
    pub fn construct(arguments: &[Value]) -> Result<Value, Thrown> {
        let argument = |index: usize| arguments.get(index).cloned().unwrap_or(Value::Null);
        let text = |index: usize| match argument(index) {
            Value::Null => None,
            given => given.to_php_string_or_stringable(),
        };
        let lossy = |index: usize| text(index).map(|text| text.to_string_lossy().into_owned());
        let parameters = argument(2).as_array().cloned().unwrap_or_default();
        let plural = argument(6);
        let constraint = argument(8);
        let constraint = crate::validator::ConstraintObject::constraint_of(&constraint)
            .transpose()
            .map_err(|error| error.to_thrown())?;
        let violation = ConstraintViolation::new(
            Message::from_value(argument(0))?,
            text(1),
            parameters,
            argument(3),
            lossy(4),
            argument(5),
        )
        .with_plural((!plural.is_null()).then(|| ops::to_int(&plural)))
        .with_code(lossy(7))
        .with_constraint(constraint)
        .with_cause(argument(9));
        Ok(Self::value(std::sync::Arc::new(violation)))
    }
}

impl php2rs_compatibility_tools::value::PhpObject for ViolationObject {
    fn class(&self) -> &str {
        CLASS
    }

    /// The private properties in their declaration order (the
    /// constructor's), with PHP's mangled names (`"\0Class\0name"`):
    /// `assertEquals()` compares them and the var dumper shows them.
    fn properties(&self) -> PhpArray {
        let violation = &self.0;
        let mut properties = PhpArray::new();
        let mut set = |name: &str, value: Value| {
            properties.insert(
                php2rs_compatibility_tools::value::Key::from_bytes(
                    format!("\0{CLASS}\0{name}").as_bytes(),
                ),
                value,
            );
        };
        set("message", violation.message.to_value());
        set(
            "messageTemplate",
            violation
                .message_template
                .clone()
                .map_or(Value::Null, Value::String),
        );
        set("parameters", Value::Array(violation.parameters.clone()));
        set("root", violation.root.clone());
        set(
            "propertyPath",
            violation
                .property_path
                .as_deref()
                .map_or(Value::Null, Value::from),
        );
        set("invalidValue", violation.invalid_value.clone());
        set("plural", violation.plural.map_or(Value::Null, Value::Int));
        set(
            "code",
            violation.code.as_deref().map_or(Value::Null, Value::from),
        );
        set(
            "constraint",
            violation
                .constraint
                .clone()
                .map_or(Value::Null, |constraint| {
                    crate::validator::ConstraintObject::value(constraint)
                }),
        );
        set("cause", violation.cause.clone());
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(CLASS)
            || class
                .eq_ignore_ascii_case("Symfony\\Component\\Validator\\ConstraintViolationInterface")
            || class.eq_ignore_ascii_case("Stringable")
    }

    fn to_php_string(&self) -> Option<php2rs_compatibility_tools::value::PhpString> {
        self.0.to_php_string().ok()
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn methods(&self) -> Vec<String> {
        [
            "getMessage",
            "getMessageTemplate",
            "getParameters",
            "getPlural",
            "getRoot",
            "getPropertyPath",
            "getInvalidValue",
            "getConstraint",
            "getCause",
            "getCode",
            "__toString",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let violation = &self.0;
        let value = match name.to_ascii_lowercase().as_str() {
            "getmessage" => violation.message.to_value(),
            "getmessagetemplate" => Value::String(violation.get_message_template()),
            "getparameters" => Value::Array(violation.parameters.clone()),
            "getplural" => violation.plural.map_or(Value::Null, Value::Int),
            "getroot" => violation.root.clone(),
            "getpropertypath" => Value::from(violation.get_property_path()),
            "getinvalidvalue" => violation.invalid_value.clone(),
            "getconstraint" => violation
                .constraint
                .clone()
                .map_or(Value::Null, |constraint| {
                    crate::validator::ConstraintObject::value(constraint)
                }),
            "getcause" => violation.cause.clone(),
            "getcode" => violation.code.as_deref().map_or(Value::Null, Value::from),
            "__tostring" => return Some(violation.to_php_string().map(Value::String)),
            _ => return None,
        };
        Some(Ok(value))
    }
}
