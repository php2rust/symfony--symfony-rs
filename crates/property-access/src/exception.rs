//! Port of Symfony\Component\PropertyAccess\Exception\*.php: the
//! component's exception classes and their marker interface.
//!
//! PHP's exceptions form a class hierarchy that callers test with
//! `instanceof`; here one [`Error`] carries its [`Class`], and
//! [`Error::is_a`] answers those tests. What an object's method or the
//! engine throws (a `TypeError`, an `Error`, a user exception) passes
//! through as [`Class::Php`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-access Exception/ExceptionInterface.php Exception/AccessException.php Exception/InvalidArgumentException.php Exception/InvalidPropertyPathException.php Exception/InvalidTypeException.php Exception/NoSuchIndexException.php Exception/NoSuchPropertyException.php Exception/OutOfBoundsException.php Exception/RuntimeException.php Exception/UnexpectedTypeException.php Exception/UninitializedPropertyException.php

use std::fmt;

use php2rs_compatibility_tools::value::{Thrown, Value};

use crate::php;
use crate::property_path::PropertyPathInterface;

const NAMESPACE: &str = "Symfony\\Component\\PropertyAccess\\Exception\\";

/// The class of an [`Error`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Class {
    /// `AccessException` (extends `RuntimeException`).
    Access,
    /// `InvalidArgumentException` (extends `\InvalidArgumentException`).
    InvalidArgument,
    /// `InvalidPropertyPathException` (extends `RuntimeException`).
    InvalidPropertyPath,
    /// `InvalidTypeException` (extends `InvalidArgumentException`), with its
    /// public readonly properties.
    InvalidType {
        expected_type: String,
        actual_type: String,
        property_path: String,
    },
    /// `NoSuchIndexException` (extends `AccessException`).
    NoSuchIndex,
    /// `NoSuchPropertyException` (extends `AccessException`).
    NoSuchProperty,
    /// `OutOfBoundsException` (extends `\OutOfBoundsException`).
    OutOfBounds,
    /// `RuntimeException` (extends `\RuntimeException`).
    Runtime,
    /// `UnexpectedTypeException` (extends `RuntimeException`).
    UnexpectedType,
    /// `UninitializedPropertyException` (extends `AccessException`).
    UninitializedProperty,
    /// What an object's method or the engine threw, as it was thrown.
    Php(Thrown),
}

impl Class {
    /// The class name, as `$e::class` gives it.
    pub fn name(&self) -> String {
        let short = match self {
            Self::Access => "AccessException",
            Self::InvalidArgument => "InvalidArgumentException",
            Self::InvalidPropertyPath => "InvalidPropertyPathException",
            Self::InvalidType { .. } => "InvalidTypeException",
            Self::NoSuchIndex => "NoSuchIndexException",
            Self::NoSuchProperty => "NoSuchPropertyException",
            Self::OutOfBounds => "OutOfBoundsException",
            Self::Runtime => "RuntimeException",
            Self::UnexpectedType => "UnexpectedTypeException",
            Self::UninitializedProperty => "UninitializedPropertyException",
            Self::Php(thrown) => return thrown.class.clone(),
        };
        format!("{NAMESPACE}{short}")
    }

    /// The class, its parents and interfaces, short names for this
    /// component's classes.
    fn ancestry(&self) -> Vec<&str> {
        let mut classes: Vec<&str> = match self {
            Self::Access => vec!["AccessException", "RuntimeException", "\\RuntimeException"],
            Self::InvalidArgument => vec!["InvalidArgumentException", "\\InvalidArgumentException"],
            Self::InvalidPropertyPath => vec![
                "InvalidPropertyPathException",
                "RuntimeException",
                "\\RuntimeException",
            ],
            Self::InvalidType { .. } => vec![
                "InvalidTypeException",
                "InvalidArgumentException",
                "\\InvalidArgumentException",
            ],
            Self::NoSuchIndex => vec![
                "NoSuchIndexException",
                "AccessException",
                "RuntimeException",
                "\\RuntimeException",
            ],
            Self::NoSuchProperty => vec![
                "NoSuchPropertyException",
                "AccessException",
                "RuntimeException",
                "\\RuntimeException",
            ],
            Self::OutOfBounds => vec!["OutOfBoundsException", "\\OutOfBoundsException"],
            Self::Runtime => vec!["RuntimeException", "\\RuntimeException"],
            Self::UnexpectedType => vec![
                "UnexpectedTypeException",
                "RuntimeException",
                "\\RuntimeException",
            ],
            Self::UninitializedProperty => vec![
                "UninitializedPropertyException",
                "AccessException",
                "RuntimeException",
                "\\RuntimeException",
            ],
            Self::Php(thrown) => {
                return php::throwable_ancestry(&thrown.class);
            }
        };
        classes.push("ExceptionInterface");
        classes
    }
}

/// An exception the accessor throws.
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

    /// `new InvalidTypeException($expectedType, $actualType,
    /// $propertyPath, $previous)`.
    pub fn invalid_type(
        expected_type: &str,
        actual_type: &str,
        property_path: &str,
        previous: Option<Self>,
    ) -> Self {
        let shown = if actual_type == "NULL" {
            "null"
        } else {
            actual_type
        };
        Self {
            message: format!(
                "Expected argument of type \"{expected_type}\", \"{shown}\" given at property path \"{property_path}\"."
            ),
            class: Class::InvalidType {
                expected_type: expected_type.to_owned(),
                actual_type: actual_type.to_owned(),
                property_path: property_path.to_owned(),
            },
            previous: previous.map(Box::new),
        }
    }

    /// `new UnexpectedTypeException($value, $path, $pathIndex)`.
    pub fn unexpected_type(
        value: &Value,
        path: &dyn PropertyPathInterface,
        path_index: i64,
    ) -> Result<Self, Self> {
        Ok(Self::new(
            Class::UnexpectedType,
            format!(
                "PropertyAccessor requires a graph of objects or arrays to operate on, but it found type \"{}\" while trying to traverse path \"{}\" at property \"{}\".",
                php::gettype(value),
                path.to_path_string(),
                path.get_element(path_index)?
            ),
        ))
    }

    /// What PHP code threw, passed through.
    pub fn php(thrown: Thrown) -> Self {
        let message = thrown.message.to_string_lossy().into_owned();
        Self::new(Class::Php(thrown), message)
    }

    /// The class name, as `$e::class` gives it.
    pub fn class_name(&self) -> String {
        self.class.name()
    }

    /// `$e instanceof $class`: `class` is a full name
    /// (`Symfony\Component\PropertyAccess\Exception\AccessException`,
    /// `TypeError`, `\Throwable`, ...).
    pub fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        if class.eq_ignore_ascii_case(&self.class.name()) {
            return true;
        }
        let own = matches!(self.class, Class::Php(_));
        self.class.ancestry().iter().any(|ancestor| {
            let full = match ancestor.strip_prefix('\\') {
                Some(global) => global.to_owned(),
                None if own => (*ancestor).to_owned(),
                None => format!("{NAMESPACE}{ancestor}"),
            };
            full.eq_ignore_ascii_case(class)
        }) || (!own && ["Exception", "Throwable"].contains(&class))
    }

    /// The exception as PHP code sees it.
    pub fn to_thrown(&self) -> Thrown {
        if let Class::Php(thrown) = &self.class {
            return thrown.clone();
        }
        let mut thrown = Thrown::new(self.class.name(), self.message.as_str(), 0);
        thrown.previous = self.previous.as_ref().map(|p| Box::new(p.to_thrown()));
        thrown
    }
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
