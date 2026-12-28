//! Port of Symfony\Component\Validator\Exception\*.php: the component's
//! exception classes and their marker interface.
//!
//! PHP's exceptions form a class hierarchy that callers test with
//! `instanceof`; here one [`Error`] carries its [`Class`], and
//! [`Error::is_a`] answers those tests. What user code (a callback, a
//! normalizer, a getter) throws passes through as [`Class::Php`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Exception/BadMethodCallException.php Exception/ConstraintDefinitionException.php Exception/ExceptionInterface.php Exception/GroupDefinitionException.php Exception/InvalidArgumentException.php Exception/InvalidOptionsException.php Exception/LogicException.php Exception/MappingException.php Exception/MissingOptionsException.php Exception/NoSuchMetadataException.php Exception/OutOfBoundsException.php Exception/RuntimeException.php Exception/UnexpectedTypeException.php Exception/UnexpectedValueException.php Exception/UnsupportedMetadataException.php Exception/ValidationFailedException.php Exception/ValidatorException.php

use std::fmt;

use php2rs_compatibility_tools::value::{Thrown, Value};

use crate::constraint_violation_list::ConstraintViolationList;

const NAMESPACE: &str = "Symfony\\Component\\Validator\\Exception\\";

/// The class of an [`Error`], with the data its getters return.
#[derive(Debug, Clone, PartialEq)]
pub enum Class {
    /// `BadMethodCallException` (extends `\BadMethodCallException`).
    BadMethodCall,
    /// `ConstraintDefinitionException` (extends `ValidatorException`).
    ConstraintDefinition,
    /// `GroupDefinitionException` (extends `ValidatorException`).
    GroupDefinition,
    /// `InvalidArgumentException` (extends `\InvalidArgumentException`).
    InvalidArgument,
    /// `InvalidOptionsException`: `getOptions()`.
    InvalidOptions(Vec<String>),
    /// `LogicException` (extends `\LogicException`).
    Logic,
    /// `MappingException` (extends `ValidatorException`).
    Mapping,
    /// `MissingOptionsException`: `getOptions()`.
    MissingOptions(Vec<String>),
    /// `NoSuchMetadataException` (extends `ValidatorException`).
    NoSuchMetadata,
    /// `OutOfBoundsException` (extends `\OutOfBoundsException`).
    OutOfBounds,
    /// `RuntimeException` (extends `\RuntimeException`).
    Runtime,
    /// `UnexpectedTypeException` (extends `ValidatorException`).
    UnexpectedType,
    /// `UnexpectedValueException`: `getExpectedType()`.
    UnexpectedValue(String),
    /// `UnsupportedMetadataException` (extends `InvalidArgumentException`).
    UnsupportedMetadata,
    /// `ValidationFailedException`: `getValue()`, `getViolations()`.
    ValidationFailed(Box<(Value, ConstraintViolationList)>),
    /// `ValidatorException` (extends `RuntimeException`).
    Validator,
    /// What user code or the engine threw, as it was thrown.
    Php(Box<Thrown>),
    /// An exception of another component that passes through (an HTTP
    /// client's), with the fully qualified classes and interfaces it is an
    /// instance of besides its own class.
    Foreign(Box<Thrown>, Vec<String>),
}

impl Class {
    /// The class name, as `$e::class` gives it.
    pub fn name(&self) -> String {
        let short = match self {
            Self::BadMethodCall => "BadMethodCallException",
            Self::ConstraintDefinition => "ConstraintDefinitionException",
            Self::GroupDefinition => "GroupDefinitionException",
            Self::InvalidArgument => "InvalidArgumentException",
            Self::InvalidOptions(_) => "InvalidOptionsException",
            Self::Logic => "LogicException",
            Self::Mapping => "MappingException",
            Self::MissingOptions(_) => "MissingOptionsException",
            Self::NoSuchMetadata => "NoSuchMetadataException",
            Self::OutOfBounds => "OutOfBoundsException",
            Self::Runtime => "RuntimeException",
            Self::UnexpectedType => "UnexpectedTypeException",
            Self::UnexpectedValue(_) => "UnexpectedValueException",
            Self::UnsupportedMetadata => "UnsupportedMetadataException",
            Self::ValidationFailed(_) => "ValidationFailedException",
            Self::Validator => "ValidatorException",
            Self::Php(thrown) | Self::Foreign(thrown, _) => return thrown.class.clone(),
        };
        format!("{NAMESPACE}{short}")
    }

    /// The class and its parents: short names for this component's
    /// classes, `\`-prefixed names for PHP's.
    fn ancestry(&self) -> Vec<&str> {
        const VALIDATOR: [&str; 4] = [
            "ValidatorException",
            "RuntimeException",
            "\\RuntimeException",
            "\\Exception",
        ];
        let own: &[&str] = match self {
            Self::BadMethodCall => &[
                "BadMethodCallException",
                "\\BadMethodCallException",
                "\\LogicException",
                "\\Exception",
            ],
            Self::ConstraintDefinition => &["ConstraintDefinitionException"],
            Self::GroupDefinition => &["GroupDefinitionException"],
            Self::InvalidArgument => &[
                "InvalidArgumentException",
                "\\InvalidArgumentException",
                "\\LogicException",
                "\\Exception",
            ],
            Self::InvalidOptions(_) => &["InvalidOptionsException"],
            Self::Logic => &["LogicException", "\\LogicException", "\\Exception"],
            Self::Mapping => &["MappingException"],
            Self::MissingOptions(_) => &["MissingOptionsException"],
            Self::NoSuchMetadata => &["NoSuchMetadataException"],
            Self::OutOfBounds => &[
                "OutOfBoundsException",
                "\\OutOfBoundsException",
                "\\RuntimeException",
                "\\Exception",
            ],
            Self::Runtime => &["RuntimeException", "\\RuntimeException", "\\Exception"],
            Self::UnexpectedType => &["UnexpectedTypeException"],
            Self::UnexpectedValue(_) => &["UnexpectedValueException", "UnexpectedTypeException"],
            Self::UnsupportedMetadata => &[
                "UnsupportedMetadataException",
                "InvalidArgumentException",
                "\\InvalidArgumentException",
                "\\LogicException",
                "\\Exception",
            ],
            Self::ValidationFailed(_) => &[
                "ValidationFailedException",
                "RuntimeException",
                "\\RuntimeException",
                "\\Exception",
            ],
            Self::Validator => &[],
            Self::Php(thrown) | Self::Foreign(thrown, _) => return php_ancestry(&thrown.class),
        };
        let mut classes = own.to_vec();
        let extends_validator = matches!(
            self,
            Self::ConstraintDefinition
                | Self::GroupDefinition
                | Self::InvalidOptions(_)
                | Self::Mapping
                | Self::MissingOptions(_)
                | Self::NoSuchMetadata
                | Self::UnexpectedType
                | Self::UnexpectedValue(_)
                | Self::Validator
        );
        if extends_validator {
            classes.extend(VALIDATOR);
        }
        classes.extend(["ExceptionInterface", "\\Throwable"]);
        classes
    }
}

/// The parents of one of PHP's own exception classes.
fn php_ancestry(class: &str) -> Vec<&str> {
    let chain: &[&str] = match class {
        "ArgumentCountError" => &["\\ArgumentCountError", "\\TypeError", "\\Error"],
        "TypeError" => &["\\TypeError", "\\Error"],
        "ValueError" => &["\\ValueError", "\\Error"],
        "Error" => &["\\Error"],
        "InvalidArgumentException" => &[
            "\\InvalidArgumentException",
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

/// An exception the validator throws.
#[derive(Debug, Clone, PartialEq)]
pub struct Error {
    pub class: Class,
    pub message: String,
    pub previous: Option<Box<Self>>,
}

impl Error {
    pub fn new(class: Class, message: impl Into<String>) -> Self {
        Self {
            class,
            message: message.into(),
            previous: None,
        }
    }

    /// `new UnexpectedTypeException($value, $expectedType)`.
    pub fn unexpected_type(value: &Value, expected_type: &str) -> Self {
        Self::new(
            Class::UnexpectedType,
            unexpected_type_message(&value.debug_type(), expected_type),
        )
    }

    /// `new UnexpectedTypeException($constraint, $expectedType)` for a
    /// constraint of class `given`.
    pub fn unexpected_constraint(given: &str, expected_type: &str) -> Self {
        Self::new(
            Class::UnexpectedType,
            unexpected_type_message(
                php2rs_compatibility_tools::value::value::debug_class_name(given),
                expected_type,
            ),
        )
    }

    /// `new UnexpectedValueException($value, $expectedType)`.
    pub fn unexpected_value(value: &Value, expected_type: &str) -> Self {
        Self::new(
            Class::UnexpectedValue(expected_type.to_owned()),
            unexpected_type_message(&value.debug_type(), expected_type),
        )
    }

    /// `new ValidationFailedException($value, $violations)`: its message
    /// is the list as a string.
    pub fn validation_failed(value: Value, violations: ConstraintViolationList) -> Self {
        let message = violations.to_php_string().to_string_lossy().into_owned();
        Self::new(
            Class::ValidationFailed(Box::new((value, violations))),
            message,
        )
    }

    /// What PHP code threw, passed through.
    pub fn php(thrown: Thrown) -> Self {
        let message = thrown.message.to_string_lossy().into_owned();
        Self::new(Class::Php(Box::new(thrown)), message)
    }

    /// The class name, as `$e::class` gives it.
    pub fn class_name(&self) -> String {
        self.class.name()
    }

    /// `getOptions()` of an `InvalidOptionsException` or a
    /// `MissingOptionsException`.
    pub fn options(&self) -> Option<&[String]> {
        match &self.class {
            Class::InvalidOptions(options) | Class::MissingOptions(options) => Some(options),
            _ => None,
        }
    }

    /// `$e instanceof $class`: `class` is a full name
    /// (`Symfony\Component\Validator\Exception\ValidatorException`,
    /// `LogicException`, `\Throwable`, ...).
    pub fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        if class.eq_ignore_ascii_case(&self.class.name()) {
            return true;
        }
        if let Class::Foreign(_, instance_of) = &self.class
            && instance_of.iter().any(|c| c.eq_ignore_ascii_case(class))
        {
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
        if let Class::Php(thrown) | Class::Foreign(thrown, _) = &self.class {
            return (**thrown).clone();
        }
        let mut thrown = Thrown::new(self.class.name(), self.message.as_str(), 0);
        thrown.previous = self.previous.as_ref().map(|p| Box::new(p.to_thrown()));
        thrown
    }
}

fn unexpected_type_message(given: &str, expected_type: &str) -> String {
    format!("Expected argument of type \"{expected_type}\", \"{given}\" given")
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
