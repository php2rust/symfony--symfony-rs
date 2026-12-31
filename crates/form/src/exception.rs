//! Port of Symfony\Component\Form\Exception: the exception classes as one
//! [`Error`] type whose [`Class`] tells them apart.
//!
//! `instanceof` is [`Error::is_a`], over each class's parents.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Exception/AccessException.php Exception/AlreadySubmittedException.php Exception/BadMethodCallException.php Exception/ErrorMappingException.php Exception/ExceptionInterface.php Exception/InvalidArgumentException.php Exception/InvalidConfigurationException.php Exception/LogicException.php Exception/OutOfBoundsException.php Exception/RuntimeException.php Exception/StringCastException.php Exception/TransformationFailedException.php Exception/UnexpectedTypeException.php Extension/Core/DataMapper/MissingConstructorArgumentsException.php

use std::fmt;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use symfony_options_resolver::exception::Error as ResolverError;

use crate::form_interface::FormRef;

/// The namespace of this component's exception classes.
const NAMESPACE: &str = "Symfony\\Component\\Form\\Exception\\";

/// The invalid message a `TransformationFailedException` carries.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InvalidMessage {
    /// `getInvalidMessage()`.
    pub message: Option<String>,
    /// `getInvalidMessageParameters()`.
    pub parameters: PhpArray,
}

/// What a `MissingConstructorArgumentsException` carries.
#[derive(Clone)]
pub struct MissingConstructorArguments {
    /// `$class`: the class whose constructor cannot be called.
    pub class: String,
    /// `$emptyForms`: the synchronized fields whose data is empty, by the
    /// property they are mapped to.
    pub empty_forms: Vec<(String, FormRef)>,
    /// `getInvalidMessage()`, `getInvalidMessageParameters()`.
    pub invalid_message: InvalidMessage,
}

impl fmt::Debug for MissingConstructorArguments {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let empty_forms: Vec<&str> = self.empty_forms.iter().map(|(n, _)| n.as_str()).collect();
        f.debug_struct("MissingConstructorArguments")
            .field("class", &self.class)
            .field("empty_forms", &empty_forms)
            .field("invalid_message", &self.invalid_message)
            .finish()
    }
}

impl PartialEq for MissingConstructorArguments {
    fn eq(&self, other: &Self) -> bool {
        self.class == other.class
            && self.invalid_message == other.invalid_message
            && self.empty_forms.len() == other.empty_forms.len()
            && self
                .empty_forms
                .iter()
                .zip(&other.empty_forms)
                .all(|(a, b)| a.0 == b.0 && std::sync::Arc::ptr_eq(&a.1, &b.1))
    }
}

/// The class of an [`Error`], with the data its getters return.
#[derive(Debug, Clone, PartialEq)]
pub enum Class {
    /// `AccessException` (extends `RuntimeException`).
    Access,
    /// `AlreadySubmittedException` (extends `LogicException`).
    AlreadySubmitted,
    /// `BadMethodCallException` (extends `\BadMethodCallException`).
    BadMethodCall,
    /// `ErrorMappingException` (extends `RuntimeException`).
    ErrorMapping,
    /// `InvalidArgumentException` (extends `\InvalidArgumentException`).
    InvalidArgument,
    /// `InvalidConfigurationException` (extends
    /// `InvalidArgumentException`).
    InvalidConfiguration,
    /// `LogicException` (extends `\LogicException`).
    Logic,
    /// `OutOfBoundsException` (extends `\OutOfBoundsException`).
    OutOfBounds,
    /// `RuntimeException` (extends `\RuntimeException`).
    Runtime,
    /// `StringCastException` (extends `RuntimeException`).
    StringCast,
    /// `TransformationFailedException` (extends `RuntimeException`):
    /// `getInvalidMessage()`, `getInvalidMessageParameters()`.
    TransformationFailed(Box<InvalidMessage>),
    /// `MissingConstructorArgumentsException` (extends
    /// `TransformationFailedException`): the constructor of a data class
    /// cannot be called because some of its arguments have no value.
    MissingConstructorArguments(Box<MissingConstructorArguments>),
    /// `UnexpectedTypeException` (extends `InvalidArgumentException`).
    UnexpectedType,
    /// What user code or the engine threw, as it was thrown.
    Php(Thrown),
}

impl Class {
    /// The class name, as `$e::class` gives it.
    pub fn name(&self) -> String {
        let short = match self {
            Self::Access => "AccessException",
            Self::AlreadySubmitted => "AlreadySubmittedException",
            Self::BadMethodCall => "BadMethodCallException",
            Self::ErrorMapping => "ErrorMappingException",
            Self::InvalidArgument => "InvalidArgumentException",
            Self::InvalidConfiguration => "InvalidConfigurationException",
            Self::Logic => "LogicException",
            Self::OutOfBounds => "OutOfBoundsException",
            Self::Runtime => "RuntimeException",
            Self::StringCast => "StringCastException",
            Self::TransformationFailed(_) => "TransformationFailedException",
            Self::MissingConstructorArguments(_) => {
                return "Symfony\\Component\\Form\\Extension\\Core\\DataMapper\\MissingConstructorArgumentsException".to_owned();
            }
            Self::UnexpectedType => "UnexpectedTypeException",
            Self::Php(thrown) => return thrown.class.clone(),
        };
        format!("{NAMESPACE}{short}")
    }

    /// The class and its parents: short names for this component's
    /// classes, `\`-prefixed names for PHP's.
    fn ancestry(&self) -> Vec<&'static str> {
        const RUNTIME: [&str; 3] = ["RuntimeException", "\\RuntimeException", "\\Exception"];
        const INVALID_ARGUMENT: [&str; 4] = [
            "InvalidArgumentException",
            "\\InvalidArgumentException",
            "\\LogicException",
            "\\Exception",
        ];
        let mut classes: Vec<&'static str> = match self {
            Self::Access => [&["AccessException"][..], &RUNTIME].concat(),
            Self::AlreadySubmitted => vec![
                "AlreadySubmittedException",
                "LogicException",
                "\\LogicException",
                "\\Exception",
            ],
            Self::BadMethodCall => vec![
                "BadMethodCallException",
                "\\BadMethodCallException",
                "\\LogicException",
                "\\Exception",
            ],
            Self::ErrorMapping => [&["ErrorMappingException"][..], &RUNTIME].concat(),
            Self::InvalidArgument => INVALID_ARGUMENT.to_vec(),
            Self::InvalidConfiguration => {
                [&["InvalidConfigurationException"][..], &INVALID_ARGUMENT].concat()
            }
            Self::Logic => vec!["LogicException", "\\LogicException", "\\Exception"],
            Self::OutOfBounds => vec![
                "OutOfBoundsException",
                "\\OutOfBoundsException",
                "\\RuntimeException",
                "\\Exception",
            ],
            Self::Runtime => RUNTIME.to_vec(),
            Self::StringCast => [&["StringCastException"][..], &RUNTIME].concat(),
            Self::TransformationFailed(_) | Self::MissingConstructorArguments(_) => {
                [&["TransformationFailedException"][..], &RUNTIME].concat()
            }
            Self::UnexpectedType => [&["UnexpectedTypeException"][..], &INVALID_ARGUMENT].concat(),
            Self::Php(thrown) => return php_ancestry(&thrown.class),
        };
        classes.extend(["ExceptionInterface", "\\Throwable"]);
        classes
    }
}

/// The parents of one of PHP's own exception classes.
fn php_ancestry(class: &str) -> Vec<&'static str> {
    let chain: &[&'static str] = match class.trim_start_matches('\\') {
        "ArgumentCountError" => &["\\ArgumentCountError", "\\TypeError", "\\Error"],
        "TypeError" => &["\\TypeError", "\\Error"],
        "ValueError" => &["\\ValueError", "\\Error"],
        "Error" => &["\\Error"],
        "InvalidArgumentException" => &[
            "\\InvalidArgumentException",
            "\\LogicException",
            "\\Exception",
        ],
        "OutOfBoundsException" => &[
            "\\OutOfBoundsException",
            "\\RuntimeException",
            "\\Exception",
        ],
        "BadMethodCallException" => &[
            "\\BadMethodCallException",
            "\\BadFunctionCallException",
            "\\LogicException",
            "\\Exception",
        ],
        "LogicException" => &["\\LogicException", "\\Exception"],
        "RuntimeException" => &["\\RuntimeException", "\\Exception"],
        _ => &["\\Exception"],
    };
    let mut classes = chain.to_vec();
    classes.push("\\Throwable");
    classes
}

/// An exception the form component throws.
#[derive(Debug, Clone, PartialEq)]
pub struct Error {
    pub class: Class,
    pub message: String,
    pub code: i64,
    pub previous: Option<Box<Self>>,
}

impl Error {
    pub fn new(class: Class, message: impl Into<String>) -> Self {
        Self {
            class,
            message: message.into(),
            code: 0,
            previous: None,
        }
    }

    /// `new TransformationFailedException($message)`.
    pub fn transformation_failed(message: impl Into<String>) -> Self {
        Self::new(Class::TransformationFailed(Box::default()), message.into())
    }

    /// `new UnexpectedTypeException($value, $expectedType)`.
    pub fn unexpected_type(value: &Value, expected_type: &str) -> Self {
        Self::new(
            Class::UnexpectedType,
            format!(
                "Expected argument of type \"{expected_type}\", \"{}\" given",
                value.debug_type()
            ),
        )
    }

    /// What PHP code threw, passed through.
    pub fn php(thrown: Thrown) -> Self {
        let message = thrown.message.to_string_lossy().into_owned();
        Self::new(Class::Php(thrown), message)
    }

    /// The exception with `previous` as its previous one.
    #[must_use]
    pub fn with_previous(mut self, previous: Self) -> Self {
        self.previous = Some(Box::new(previous));
        self
    }

    /// The class name, as `$e::class` gives it.
    pub fn class_name(&self) -> String {
        self.class.name()
    }

    /// `getInvalidMessage()` and `getInvalidMessageParameters()` of a
    /// `TransformationFailedException`.
    pub fn invalid_message(&self) -> Option<&InvalidMessage> {
        match &self.class {
            Class::TransformationFailed(invalid) => Some(invalid),
            Class::MissingConstructorArguments(missing) => Some(&missing.invalid_message),
            _ => None,
        }
    }

    /// `setInvalidMessage($invalidMessage, $invalidMessageParameters)` of a
    /// `TransformationFailedException`; other classes have no such method
    /// and are left as they are.
    pub fn set_invalid_message(&mut self, message: Option<String>, parameters: PhpArray) {
        let invalid = match &mut self.class {
            Class::TransformationFailed(invalid) => &mut **invalid,
            Class::MissingConstructorArguments(missing) => &mut missing.invalid_message,
            _ => return,
        };
        *invalid = InvalidMessage {
            message,
            parameters,
        };
    }

    /// `$e instanceof $class`: `class` is a full name
    /// (`Symfony\Component\Form\Exception\RuntimeException`,
    /// `InvalidArgumentException`, `\Throwable`, ...).
    pub fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        if class.eq_ignore_ascii_case(&self.class.name()) {
            return true;
        }
        self.class.ancestry().iter().any(|ancestor| {
            let full = match ancestor.strip_prefix('\\') {
                Some(global) => global.to_owned(),
                None => format!("{NAMESPACE}{ancestor}"),
            };
            full.eq_ignore_ascii_case(class)
        })
    }

    /// The exception as PHP code sees it.
    pub fn to_thrown(&self) -> Thrown {
        if let Class::Php(thrown) = &self.class {
            return thrown.clone();
        }
        let mut thrown = Thrown::new(self.class.name(), self.message.as_str(), self.code);
        thrown.previous = self.previous.as_ref().map(|p| Box::new(p.to_thrown()));
        thrown
    }
}

/// The exception as a PHP object (a `FormError`'s cause): its class is
/// the exception's class, and [`error_of`] gives the error back.
#[derive(Debug, Clone)]
pub struct ErrorObject(pub Error, String);

impl php2rs_compatibility_tools::value::PhpObject for ErrorObject {
    fn class(&self) -> &str {
        &self.1
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.0.is_a(class)
    }
}

impl Error {
    /// The exception as a PHP value ([`ErrorObject`]).
    pub fn to_value(&self) -> Value {
        Value::new_object(ErrorObject(self.clone(), self.class_name()))
    }
}

/// The error a PHP value holds ([`Error::to_value`]).
pub fn error_of(value: &Value) -> Option<Error> {
    value
        .as_object()?
        .downcast_ref::<ErrorObject>()
        .map(|object| object.0.clone())
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class.name(), self.message)
    }
}

impl std::error::Error for Error {}

impl From<Thrown> for Error {
    fn from(thrown: Thrown) -> Self {
        Self::php(thrown)
    }
}

/// An error of a type's `configureOptions()`: the same PHP exception.
impl From<ResolverError> for Error {
    fn from(error: ResolverError) -> Self {
        let class = error.class().name();
        Self::php(Thrown::new(class, error.message().clone(), 0))
    }
}
