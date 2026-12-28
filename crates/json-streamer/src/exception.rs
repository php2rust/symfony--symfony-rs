//! Port of the Exception namespace of symfony/json-streamer: one [`Error`]
//! type whose [`Class`] names the PHP exception class.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Exception/ExceptionInterface.php Exception/InvalidArgumentException.php Exception/InvalidStreamException.php Exception/LogicException.php Exception/NotEncodableValueException.php Exception/RuntimeException.php Exception/UnexpectedValueException.php Exception/UnsupportedException.php

use std::fmt;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_compatibility_tools::value::json::JsonError;

/// The PHP class of an [`Error`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// `Symfony\Component\JsonStreamer\Exception\InvalidArgumentException`.
    InvalidArgument,
    /// `Symfony\Component\JsonStreamer\Exception\InvalidStreamException`.
    InvalidStream,
    /// `Symfony\Component\JsonStreamer\Exception\LogicException`.
    Logic,
    /// `Symfony\Component\JsonStreamer\Exception\NotEncodableValueException`.
    NotEncodableValue,
    /// `Symfony\Component\JsonStreamer\Exception\RuntimeException`.
    Runtime,
    /// `Symfony\Component\JsonStreamer\Exception\UnexpectedValueException`.
    UnexpectedValue,
    /// `Symfony\Component\JsonStreamer\Exception\UnsupportedException`.
    Unsupported,
    /// An exception of PHP itself or of PHP code (a `\TypeError`, what a
    /// transformer threw), going through: see [`Error::php`].
    Php,
}

const NAMESPACE: &str = "Symfony\\Component\\JsonStreamer\\Exception\\";

impl Class {
    /// The short class name.
    const fn short_name(self) -> &'static str {
        match self {
            Self::InvalidArgument => "InvalidArgumentException",
            Self::InvalidStream => "InvalidStreamException",
            Self::Logic => "LogicException",
            Self::NotEncodableValue => "NotEncodableValueException",
            Self::Runtime => "RuntimeException",
            Self::UnexpectedValue => "UnexpectedValueException",
            Self::Unsupported => "UnsupportedException",
            Self::Php => "",
        }
    }

    /// The PHP class name (`Throwable` for [`Class::Php`]: see
    /// [`Error::class_name`]).
    pub fn name(self) -> String {
        if self == Self::Php {
            return "Throwable".to_owned();
        }
        format!("{NAMESPACE}{}", self.short_name())
    }

    /// The class, its parents and its interfaces, as `instanceof` sees
    /// them.
    pub fn ancestry(self) -> Vec<String> {
        let parents: &[&str] = match self {
            Self::Php => return vec!["Throwable".to_owned()],
            Self::InvalidArgument => &["InvalidArgumentException", "LogicException"],
            Self::Unsupported => &[
                "Symfony\\Component\\JsonStreamer\\Exception\\InvalidArgumentException",
                "InvalidArgumentException",
                "LogicException",
            ],
            Self::Logic => &["LogicException"],
            Self::Runtime => &["RuntimeException"],
            Self::UnexpectedValue => &["UnexpectedValueException", "RuntimeException"],
            Self::InvalidStream | Self::NotEncodableValue => &[
                "Symfony\\Component\\JsonStreamer\\Exception\\UnexpectedValueException",
                "UnexpectedValueException",
                "RuntimeException",
            ],
        };
        let mut ancestry = vec![self.name()];
        ancestry.extend(parents.iter().map(|p| (*p).to_owned()));
        ancestry.push(format!("{NAMESPACE}ExceptionInterface"));
        ancestry.push("Exception".to_owned());
        ancestry.push("Throwable".to_owned());
        ancestry
    }
}

/// The exception an [`Error`] wraps (`getPrevious()`).
#[derive(Debug, Clone)]
pub enum Previous {
    /// A `\JsonException` of `json_encode()` or `json_decode()`.
    Json(JsonError),
    /// Another exception of this crate.
    Error(Box<Error>),
    /// What PHP code (a transformer, a property hook) threw.
    Thrown(Thrown),
}

/// An exception of symfony/json-streamer.
#[derive(Debug, Clone)]
pub struct Error {
    class: Class,
    message: String,
    code: i64,
    previous: Option<Previous>,
}

impl Error {
    /// `new $class($message)`.
    pub fn new(class: Class, message: impl Into<String>) -> Self {
        Self {
            class,
            message: message.into(),
            code: 0,
            previous: None,
        }
    }

    /// A PHP exception going through unchanged.
    pub fn php(thrown: Thrown) -> Self {
        Self {
            class: Class::Php,
            message: thrown.message.to_string_lossy().into_owned(),
            code: thrown.code,
            previous: Some(Previous::Thrown(thrown)),
        }
    }

    /// `new InvalidArgumentException($message)`.
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new(Class::InvalidArgument, message)
    }

    /// `new InvalidStreamException($message)`.
    pub fn invalid_stream(message: impl Into<String>) -> Self {
        Self::new(Class::InvalidStream, message)
    }

    /// `new LogicException($message)`.
    pub fn logic(message: impl Into<String>) -> Self {
        Self::new(Class::Logic, message)
    }

    /// `new NotEncodableValueException($message)`.
    pub fn not_encodable_value(message: impl Into<String>) -> Self {
        Self::new(Class::NotEncodableValue, message)
    }

    /// `new RuntimeException($message)`.
    pub fn runtime(message: impl Into<String>) -> Self {
        Self::new(Class::Runtime, message)
    }

    /// `new UnexpectedValueException($message)`.
    pub fn unexpected_value(message: impl Into<String>) -> Self {
        Self::new(Class::UnexpectedValue, message)
    }

    /// `new UnsupportedException($message)`.
    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::new(Class::Unsupported, message)
    }

    /// `throw new UnsupportedException("Cannot resolve ...: ...", 0, $e)`
    /// for an exception of symfony/type-info; any other one goes through.
    #[must_use]
    pub(crate) fn cannot_resolve(self, subject: &str) -> Self {
        let Some(Previous::Thrown(thrown)) = &self.previous else {
            return self;
        };
        if self.class != Class::Php
            || !thrown
                .class
                .starts_with("Symfony\\Component\\TypeInfo\\Exception\\")
        {
            return self;
        }
        Self::unsupported(format!("Cannot resolve {subject}: {}", self.message))
            .with_previous(Previous::Thrown(thrown.clone()))
    }

    /// The same exception with `$code`.
    #[must_use]
    pub const fn with_code(mut self, code: i64) -> Self {
        self.code = code;
        self
    }

    /// The same exception with `$previous`.
    #[must_use]
    pub fn with_previous(mut self, previous: Previous) -> Self {
        self.previous = Some(previous);
        self
    }

    /// The exception's class.
    pub const fn class(&self) -> Class {
        self.class
    }

    /// `$e::class`.
    pub fn class_name(&self) -> String {
        match (&self.class, &self.previous) {
            (Class::Php, Some(Previous::Thrown(thrown))) => thrown.class.clone(),
            (class, _) => class.name(),
        }
    }

    /// `$e instanceof $class`, for a class or interface name.
    pub fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        if self.class == Class::Php {
            return class.eq_ignore_ascii_case("Throwable")
                || self.class_name().eq_ignore_ascii_case(class);
        }
        self.class
            .ancestry()
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    /// `getMessage()`.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// `getCode()`.
    pub const fn code(&self) -> i64 {
        self.code
    }

    /// `getPrevious()`.
    pub const fn previous(&self) -> Option<&Previous> {
        self.previous.as_ref()
    }

    /// The error as a PHP exception object, for a place that takes any
    /// `\Throwable` (a lazy object's initializer): the class, message,
    /// code and previous exceptions are kept.
    pub fn to_thrown(&self) -> Thrown {
        if let (Class::Php, Some(Previous::Thrown(thrown))) = (&self.class, &self.previous) {
            return thrown.clone();
        }
        let mut thrown = Thrown::new(self.class_name(), self.message.clone(), self.code);
        thrown.previous = match &self.previous {
            None => None,
            Some(Previous::Thrown(previous)) => Some(Box::new(previous.clone())),
            Some(Previous::Error(previous)) => Some(Box::new(previous.to_thrown())),
            Some(Previous::Json(json)) => Some(Box::new(Thrown::new(
                "JsonException",
                json.message(),
                json.code(),
            ))),
        };
        thrown
    }

    /// An exception that [`Error::to_thrown`] made, back as this crate's
    /// error; any other exception goes through as [`Error::php`].
    pub fn from_thrown(thrown: Thrown) -> Self {
        let class = [
            Class::InvalidArgument,
            Class::InvalidStream,
            Class::Logic,
            Class::NotEncodableValue,
            Class::Runtime,
            Class::UnexpectedValue,
            Class::Unsupported,
        ]
        .into_iter()
        .find(|class| class.name() == thrown.class);
        let Some(class) = class else {
            return Self::php(thrown);
        };
        let previous = thrown.previous.map(|previous| {
            if previous.class == "JsonException"
                && let Some(json) = json_error(previous.code)
            {
                return Previous::Json(json);
            }
            match Self::from_thrown(*previous) {
                Self {
                    class: Class::Php,
                    previous: Some(Previous::Thrown(thrown)),
                    ..
                } => Previous::Thrown(thrown),
                error => Previous::Error(Box::new(error)),
            }
        });
        Self {
            class,
            message: thrown.message.to_string_lossy().into_owned(),
            code: thrown.code,
            previous,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class_name(), self.message)
    }
}

impl std::error::Error for Error {}

/// The `JsonError` of a `\JsonException` code.
fn json_error(code: i64) -> Option<JsonError> {
    [
        JsonError::Depth,
        JsonError::StateMismatch,
        JsonError::CtrlChar,
        JsonError::Syntax,
        JsonError::Utf8,
        JsonError::InfOrNan,
        JsonError::InvalidPropertyName,
        JsonError::Utf16,
        JsonError::NonBackedEnum,
        JsonError::UnsupportedType,
    ]
    .into_iter()
    .find(|json| json.code() == code)
}

/// A type-info exception goes through as PHP lets it.
impl From<symfony_type_info::Exception> for Error {
    fn from(exception: symfony_type_info::Exception) -> Self {
        match exception {
            symfony_type_info::Exception::Thrown(thrown) => Self::php(thrown),
            other => Self::php(Thrown::new(other.class(), other.message(), 0)),
        }
    }
}
