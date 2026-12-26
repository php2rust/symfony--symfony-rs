//! Port of Symfony\Component\Mime\Exception\ExceptionInterface.php,
//! LogicException.php, InvalidArgumentException.php, RuntimeException.php,
//! KeyNotFoundException.php, RfcComplianceException.php and AddressEncoderException.php: the
//! exceptions of the component.
//!
//! One error type carries the class PHP would throw, so callers can test
//! it as `catch`/`instanceof` would ([`Error::is_a`]). Messages are
//! upstream's.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Exception/ExceptionInterface.php Exception/LogicException.php Exception/InvalidArgumentException.php Exception/RuntimeException.php Exception/KeyNotFoundException.php Exception/RfcComplianceException.php Exception/AddressEncoderException.php

/// The exception classes this crate throws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// `Symfony\Component\Mime\Exception\LogicException`.
    Logic,
    /// A class of another library (a Twig error a body renderer throws):
    /// the error carries its ancestry ([`Error::foreign`]).
    Foreign,
    /// `Symfony\Component\Mime\Exception\InvalidArgumentException`.
    InvalidArgument,
    /// `Symfony\Component\Mime\Exception\RuntimeException`.
    Runtime,
    /// `Symfony\Component\Mime\Exception\KeyNotFoundException`.
    KeyNotFound,
    /// `Symfony\Component\Mime\Exception\RfcComplianceException`.
    RfcCompliance,
    /// `Symfony\Component\Mime\Exception\AddressEncoderException`.
    AddressEncoder,
    /// PHP's `TypeError`: an argument of the wrong type.
    Type,
    /// PHP's `BadMethodCallException`: `unserialize()` data a class
    /// refuses.
    BadMethodCall,
    /// PHP's own `RuntimeException` (not the component's).
    SplRuntime,
    /// PHP's `Error` (not a `TypeError`): e.g. invalid serialization data
    /// for a `DateTimeImmutable`.
    PhpError,
    /// Input this port does not reproduce; not a PHP class. It is refused
    /// rather than approximated.
    NotPorted,
}

impl Class {
    /// The class name, as `$e::class` gives it.
    pub const fn name(self) -> &'static str {
        self.ancestry()[0]
    }

    /// The classes and interfaces it is an instance of, itself first.
    pub const fn ancestry(self) -> &'static [&'static str] {
        match self {
            Self::Logic => &[
                "Symfony\\Component\\Mime\\Exception\\LogicException",
                "Symfony\\Component\\Mime\\Exception\\ExceptionInterface",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::InvalidArgument => &[
                "Symfony\\Component\\Mime\\Exception\\InvalidArgumentException",
                "Symfony\\Component\\Mime\\Exception\\ExceptionInterface",
                "InvalidArgumentException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::Runtime => &[
                "Symfony\\Component\\Mime\\Exception\\RuntimeException",
                "Symfony\\Component\\Mime\\Exception\\ExceptionInterface",
                "RuntimeException",
                "Exception",
                "Throwable",
            ],
            Self::KeyNotFound => &[
                "Symfony\\Component\\Mime\\Exception\\KeyNotFoundException",
                "Symfony\\Component\\Mime\\Exception\\RuntimeException",
                "Symfony\\Component\\Mime\\Exception\\ExceptionInterface",
                "RuntimeException",
                "Exception",
                "Throwable",
            ],
            Self::RfcCompliance => &[
                "Symfony\\Component\\Mime\\Exception\\RfcComplianceException",
                "Symfony\\Component\\Mime\\Exception\\ExceptionInterface",
                "InvalidArgumentException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::AddressEncoder => &[
                "Symfony\\Component\\Mime\\Exception\\AddressEncoderException",
                "Symfony\\Component\\Mime\\Exception\\RfcComplianceException",
                "Symfony\\Component\\Mime\\Exception\\ExceptionInterface",
                "InvalidArgumentException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::Type => &["TypeError", "Error", "Throwable"],
            Self::BadMethodCall => &[
                "BadMethodCallException",
                "BadFunctionCallException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::SplRuntime => &["RuntimeException", "Exception", "Throwable"],
            Self::PhpError => &["Error", "Throwable"],
            Self::NotPorted => &["NotPorted"],
            Self::Foreign => &["Throwable"],
        }
    }
}

/// An exception thrown by this crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    class: Class,
    message: String,
    /// The ancestry of a [`Class::Foreign`] error, itself first.
    foreign: Vec<String>,
}

impl Error {
    pub fn new(class: Class, message: impl Into<String>) -> Self {
        Self {
            class,
            message: message.into(),
            foreign: Vec::new(),
        }
    }

    /// An exception of another library: its class and the classes it
    /// extends or implements (`ancestry`, itself first), and its message.
    pub fn foreign(ancestry: Vec<String>, message: impl Into<String>) -> Self {
        Self {
            class: Class::Foreign,
            message: message.into(),
            foreign: ancestry,
        }
    }

    /// The class name (`get_class()`).
    pub fn class_name(&self) -> &str {
        match self.class {
            Class::Foreign => self.foreign.first().map_or("Throwable", String::as_str),
            class => class.name(),
        }
    }

    /// The class and the classes it extends or implements, itself first.
    pub fn ancestry(&self) -> Vec<&str> {
        match self.class {
            Class::Foreign => self.foreign.iter().map(String::as_str).collect(),
            class => class.ancestry().to_vec(),
        }
    }

    pub fn class(&self) -> Class {
        self.class
    }

    /// `getMessage()`.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// `$e instanceof $class`.
    pub fn is_a(&self, class: &str) -> bool {
        self.ancestry().contains(&class)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.class_name(), self.message)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;
