//! Port of the Exception namespace of symfony/object-mapper: one [`Error`]
//! type whose [`Class`] names the PHP exception class. An exception that
//! PHP code threw through the mapper (a transform, a constructor, a
//! property type) keeps its own class ([`Class::Php`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Exception/ExceptionInterface.php Exception/InvalidArgumentException.php Exception/LogicException.php Exception/MappingException.php Exception/MappingTransformException.php Exception/NoSuchCallableException.php Exception/NoSuchPropertyException.php Exception/RuntimeException.php

use std::fmt;

use php2rs_compatibility_tools::value::Thrown;

const NS: &str = "Symfony\\Component\\ObjectMapper\\Exception\\";

/// `Symfony\Component\ObjectMapper\Exception\ExceptionInterface`.
pub const EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\ObjectMapper\\Exception\\ExceptionInterface";

/// The PHP class of an [`Error`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// `InvalidArgumentException` (extends `\InvalidArgumentException`).
    InvalidArgument,
    /// `LogicException` (extends `\LogicException`).
    Logic,
    /// `MappingException` (extends the component's `RuntimeException`).
    Mapping,
    /// `MappingTransformException` (extends the component's
    /// `RuntimeException`).
    MappingTransform,
    /// `NoSuchCallableException` (extends `MappingException`).
    NoSuchCallable,
    /// `NoSuchPropertyException` (extends `MappingException`).
    NoSuchProperty,
    /// `RuntimeException` (extends `\RuntimeException`).
    Runtime,
    /// Any other class: what PHP code threw.
    Php,
}

impl Class {
    /// The short class name of a component exception.
    const fn short_name(self) -> Option<&'static str> {
        Some(match self {
            Self::InvalidArgument => "InvalidArgumentException",
            Self::Logic => "LogicException",
            Self::Mapping => "MappingException",
            Self::MappingTransform => "MappingTransformException",
            Self::NoSuchCallable => "NoSuchCallableException",
            Self::NoSuchProperty => "NoSuchPropertyException",
            Self::Runtime => "RuntimeException",
            Self::Php => return None,
        })
    }

    /// The parent classes and interfaces, nearest first.
    fn ancestry(self) -> &'static [&'static str] {
        const RUNTIME: &[&str] = &[
            "Symfony\\Component\\ObjectMapper\\Exception\\RuntimeException",
            "RuntimeException",
            "Exception",
            EXCEPTION_INTERFACE,
            "Throwable",
        ];
        const MAPPING: &[&str] = &[
            "Symfony\\Component\\ObjectMapper\\Exception\\MappingException",
            "Symfony\\Component\\ObjectMapper\\Exception\\RuntimeException",
            "RuntimeException",
            "Exception",
            EXCEPTION_INTERFACE,
            "Throwable",
        ];
        match self {
            Self::InvalidArgument => &[
                "InvalidArgumentException",
                "LogicException",
                "Exception",
                EXCEPTION_INTERFACE,
                "Throwable",
            ],
            Self::Logic => &[
                "LogicException",
                "Exception",
                EXCEPTION_INTERFACE,
                "Throwable",
            ],
            Self::Mapping | Self::MappingTransform | Self::Runtime => RUNTIME,
            Self::NoSuchCallable | Self::NoSuchProperty => MAPPING,
            Self::Php => &[],
        }
    }

    fn from_name(name: &str) -> Self {
        let Some(short) = name.strip_prefix(NS) else {
            return Self::Php;
        };
        [
            Self::InvalidArgument,
            Self::Logic,
            Self::Mapping,
            Self::MappingTransform,
            Self::NoSuchCallable,
            Self::NoSuchProperty,
            Self::Runtime,
        ]
        .into_iter()
        .find(|c| c.short_name() == Some(short))
        .unwrap_or(Self::Php)
    }
}

/// An exception the mapper throws, or one PHP code threw through it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    class: Class,
    thrown: Thrown,
}

/// A mapper result.
pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// `new $class($message)`.
    pub fn new(class: Class, message: impl Into<String>) -> Self {
        let name = class
            .short_name()
            .map_or_else(|| "Exception".to_owned(), |s| format!("{NS}{s}"));
        Self {
            class,
            thrown: Thrown::new(name, message.into(), 0),
        }
    }

    /// `new MappingException($message)`.
    pub fn mapping(message: impl Into<String>) -> Self {
        Self::new(Class::Mapping, message)
    }

    /// `new $class($previous->getMessage(), $previous->getCode(),
    /// $previous)`.
    #[must_use]
    pub fn wrap(class: Class, previous: Self) -> Self {
        let mut error = Self::new(class, previous.message());
        error.thrown.code = previous.thrown.code;
        error.thrown.previous = Some(Box::new(previous.thrown));
        error
    }

    /// The exception's class kind.
    pub const fn class(&self) -> Class {
        self.class
    }

    /// The exception's class name.
    pub fn class_name(&self) -> &str {
        &self.thrown.class
    }

    /// `getMessage()`.
    pub fn message(&self) -> String {
        self.thrown.message.to_string_lossy().into_owned()
    }

    /// `getCode()`.
    pub const fn code(&self) -> i64 {
        self.thrown.code
    }

    /// `getPrevious()`.
    pub fn previous(&self) -> Option<Self> {
        self.thrown.previous.as_deref().cloned().map(Self::from)
    }

    /// `$e instanceof $class` for the component's exceptions and their
    /// PHP parents.
    pub fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.thrown.class.eq_ignore_ascii_case(class)
            || self
                .class
                .ancestry()
                .iter()
                .any(|c| c.eq_ignore_ascii_case(class))
    }

    /// The exception as a PHP exception value.
    pub fn thrown(&self) -> &Thrown {
        &self.thrown
    }

    /// The exception as a PHP exception value.
    pub fn into_thrown(self) -> Thrown {
        self.thrown
    }
}

impl From<Thrown> for Error {
    fn from(thrown: Thrown) -> Self {
        Self {
            class: Class::from_name(&thrown.class),
            thrown,
        }
    }
}

impl From<Error> for Thrown {
    fn from(error: Error) -> Self {
        error.thrown
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.thrown.class, self.message())
    }
}

impl std::error::Error for Error {}
