//! Port of Symfony\Component\Console\Exception\*.php: the exception classes
//! a console error can be, each with its message.
//!
//! An exception from elsewhere (a command's own `throw`, a listener)
//! is `ConsoleError::Thrown`: PHP's exception object with its class,
//! message, code and previous exception. Its `file` and `line`
//! properties, when set, are where it was thrown, as
//! `Application::renderThrowable()` prints them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Exception/ExceptionInterface.php Exception/InvalidArgumentException.php Exception/RuntimeException.php Exception/LogicException.php Exception/CommandNotFoundException.php Exception/NamespaceNotFoundException.php Exception/InvalidOptionException.php Exception/MissingInputException.php Exception/UnexpectedArgumentException.php

use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::Thrown;

/// A console exception: its class and message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConsoleError {
    /// `InvalidArgumentException` (extends `\InvalidArgumentException`).
    InvalidArgument(String),
    /// `InvalidOptionException` (extends `\InvalidArgumentException`).
    InvalidOption(String),
    /// `RuntimeException` (extends `\RuntimeException`).
    Runtime(String),
    /// `UnexpectedArgumentException` (extends `RuntimeException`): an
    /// argument that the input definition does not expect.
    UnexpectedArgument(String),
    /// `LogicException` (extends `\LogicException`).
    Logic(String),
    /// `MissingInputException` (extends `RuntimeException`): a question
    /// got no input.
    MissingInput(String),
    /// `CommandNotFoundException`, with the alternatives it suggests.
    CommandNotFound(String, Vec<String>),
    /// `NamespaceNotFoundException` (extends `CommandNotFoundException`).
    NamespaceNotFound(String, Vec<String>),
    /// An error from the command's own code, already formatted by its
    /// class name.
    Other { class: String, message: String },
    /// Any other exception or error, as PHP's object: class, message,
    /// code, previous exception and properties (`file`, `line`).
    Thrown(Thrown),
}

/// The classes that extend `\Error` and not `\Exception`.
const ERROR_CLASSES: [&str; 10] = [
    "Error",
    "TypeError",
    "ValueError",
    "ArithmeticError",
    "DivisionByZeroError",
    "ArgumentCountError",
    "AssertionError",
    "CompileError",
    "ParseError",
    "UnhandledMatchError",
];

impl ConsoleError {
    /// The PHP class, as `$e::class` gives it.
    pub fn class(&self) -> &str {
        match self {
            Self::InvalidArgument(_) => {
                "Symfony\\Component\\Console\\Exception\\InvalidArgumentException"
            }
            Self::InvalidOption(_) => {
                "Symfony\\Component\\Console\\Exception\\InvalidOptionException"
            }
            Self::Runtime(_) => "Symfony\\Component\\Console\\Exception\\RuntimeException",
            Self::UnexpectedArgument(_) => {
                "Symfony\\Component\\Console\\Exception\\UnexpectedArgumentException"
            }
            Self::Logic(_) => "Symfony\\Component\\Console\\Exception\\LogicException",
            Self::MissingInput(_) => {
                "Symfony\\Component\\Console\\Exception\\MissingInputException"
            }
            Self::CommandNotFound(..) => {
                "Symfony\\Component\\Console\\Exception\\CommandNotFoundException"
            }
            Self::NamespaceNotFound(..) => {
                "Symfony\\Component\\Console\\Exception\\NamespaceNotFoundException"
            }
            Self::Other { class, .. } | Self::Thrown(Thrown { class, .. }) => class,
        }
    }

    pub fn message(&self) -> &str {
        match self {
            Self::Thrown(thrown) => std::str::from_utf8(thrown.message.as_bytes()).unwrap_or(""),
            Self::InvalidArgument(m)
            | Self::InvalidOption(m)
            | Self::Runtime(m)
            | Self::UnexpectedArgument(m)
            | Self::Logic(m)
            | Self::MissingInput(m)
            | Self::CommandNotFound(m, _)
            | Self::NamespaceNotFound(m, _)
            | Self::Other { message: m, .. } => m,
        }
    }

    /// `instanceof \InvalidArgumentException`.
    pub fn is_invalid_argument(&self) -> bool {
        matches!(
            self,
            Self::InvalidArgument(_)
                | Self::InvalidOption(_)
                | Self::CommandNotFound(..)
                | Self::NamespaceNotFound(..)
        )
    }

    /// `instanceof \RuntimeException`.
    pub fn is_runtime(&self) -> bool {
        matches!(
            self,
            Self::Runtime(_) | Self::UnexpectedArgument(_) | Self::MissingInput(_)
        )
    }

    /// `instanceof CommandNotFoundException`: its alternatives.
    pub fn alternatives(&self) -> Option<&[String]> {
        match self {
            Self::CommandNotFound(_, a) | Self::NamespaceNotFound(_, a) => Some(a),
            _ => None,
        }
    }

    /// `instanceof ExceptionInterface`: one of Console's own exceptions.
    pub fn is_console_exception(&self) -> bool {
        match self {
            Self::Other { .. } => false,
            // A thrown class of `Symfony\Component\Console\Exception\` (for example
            // `InputValidationFailedException`) implements `ExceptionInterface`.
            Self::Thrown(Thrown { class, .. }) => class
                .trim_start_matches('\\')
                .starts_with("Symfony\\Component\\Console\\Exception\\"),
            _ => true,
        }
    }

    /// `instanceof \Error` (and not `\Exception`).
    pub fn is_error(&self) -> bool {
        match self {
            Self::Other { class, .. } | Self::Thrown(Thrown { class, .. }) => {
                ERROR_CLASSES.contains(&class.trim_start_matches('\\'))
            }
            _ => false,
        }
    }

    /// `getCode()`.
    pub fn code(&self) -> i64 {
        match self {
            Self::Thrown(thrown) => thrown.code,
            _ => 0,
        }
    }

    /// `getPrevious()`.
    pub fn previous(&self) -> Option<Self> {
        match self {
            Self::Thrown(Thrown {
                previous: Some(previous),
                ..
            }) => Some(Self::Thrown((**previous).clone())),
            _ => None,
        }
    }

    /// `getFile()`: where it was thrown, when known.
    pub fn file(&self) -> Option<String> {
        match self {
            Self::Thrown(thrown) => thrown
                .property("file")
                .and_then(|v| php_value::ops::to_string(v).ok())
                .map(|s| String::from_utf8_lossy(s.as_bytes()).into_owned()),
            _ => None,
        }
    }

    /// `getLine()`: where it was thrown, when known.
    pub fn line(&self) -> Option<i64> {
        match self {
            Self::Thrown(thrown) => match thrown.property("line") {
                Some(php_value::Value::Int(line)) => Some(*line),
                _ => None,
            },
            _ => None,
        }
    }

    /// `new $class($message, $code, $previous)` thrown at `$file:$line`.
    pub fn thrown_at(
        class: &str,
        message: &str,
        code: i64,
        previous: Option<Self>,
        at: Option<(&str, i64)>,
    ) -> Self {
        let mut thrown = Thrown::new(class, message, code);
        if let Some((file, line)) = at {
            thrown = thrown
                .with_property("file", file.into())
                .with_property("line", line.into());
        }
        thrown.previous = previous.map(|p| Box::new(p.into_thrown()));
        Self::Thrown(thrown)
    }

    /// The exception as PHP's object.
    pub fn into_thrown(self) -> Thrown {
        match self {
            Self::Thrown(thrown) => thrown,
            other => Thrown::new(other.class(), other.message(), 0),
        }
    }

    /// [`Self::from_throwable`] for a shared error (a PSR-11 container's).
    pub fn from_shared_throwable(
        error: &std::sync::Arc<dyn std::error::Error + Send + Sync>,
    ) -> Self {
        let error: &(dyn std::error::Error + 'static) = &**error;
        if let Some(error) = error.downcast_ref::<Self>() {
            return error.clone();
        }
        match error.downcast_ref::<Thrown>() {
            Some(thrown) => Self::Thrown(thrown.clone()),
            None => Self::Thrown(Thrown::new("Exception", error.to_string(), 0)),
        }
    }

    /// An exception from another component: a `ConsoleError` or a
    /// `Thrown` comes back as it is; any other error is an `\Exception`
    /// with its message.
    pub fn from_throwable(error: Box<dyn std::error::Error + Send + Sync>) -> Self {
        let error = match error.downcast::<Self>() {
            Ok(error) => return *error,
            Err(error) => error,
        };
        match error.downcast::<Thrown>() {
            Ok(thrown) => Self::Thrown(*thrown),
            Err(error) => Self::Thrown(Thrown::new("Exception", error.to_string(), 0)),
        }
    }
}

impl std::fmt::Display for ConsoleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for ConsoleError {}

pub type Result<T, E = ConsoleError> = std::result::Result<T, E>;
