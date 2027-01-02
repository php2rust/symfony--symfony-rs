//! Port of Symfony\Component\Translation\Exception's classes that the
//! ported files throw: `InvalidResourceException`, `NotFoundResourceException`,
//! `InvalidArgumentException`, `LogicException`, `RuntimeException`, and the
//! provider ones (`IncompleteDsnException`, `MissingRequiredOptionException`,
//! `UnsupportedSchemeException`, made by
//! `provider::unsupported_scheme_exception()`), as classes of the crate's one [`Error`].
//! `ProviderException` keeps its response and debug text: it is
//! [`ProviderException`], whose [`Error`] has the class
//! [`Class::Provider`]. PHP's own errors that the loader
//! lets through (`ValueError`, `TypeError`) are classes too, and so is
//! symfony/config's exception a loader wraps (the previous exception).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Exception/ExceptionInterface.php Exception/InvalidResourceException.php Exception/NotFoundResourceException.php Exception/InvalidArgumentException.php Exception/LogicException.php Exception/RuntimeException.php Exception/IncompleteDsnException.php Exception/MissingRequiredOptionException.php Exception/ProviderException.php Exception/ProviderExceptionInterface.php

use std::fmt;

/// The class of an [`Error`].
#[derive(Clone, Debug, PartialEq)]
pub enum Class {
    /// `Exception\InvalidResourceException` (extends
    /// `\InvalidArgumentException`).
    InvalidResource,
    /// `Exception\NotFoundResourceException` (extends
    /// `\InvalidArgumentException`).
    NotFoundResource,
    /// `Exception\InvalidArgumentException` (extends
    /// `\InvalidArgumentException`).
    InvalidArgument,
    /// PHP native `\InvalidArgumentException` (invalid catalogue batch).
    NativeInvalidArgument,
    /// `Exception\LogicException` (extends `\LogicException`).
    Logic,
    /// `Exception\RuntimeException` (extends `\RuntimeException`).
    Runtime,
    /// `Exception\IncompleteDsnException` (extends
    /// `Exception\InvalidArgumentException`).
    IncompleteDsn,
    /// `Exception\MissingRequiredOptionException` (extends
    /// `Exception\IncompleteDsnException`).
    MissingRequiredOption,
    /// `Exception\UnsupportedSchemeException` (extends
    /// `Exception\LogicException`).
    UnsupportedScheme,
    /// `Exception\ProviderException` (extends `Exception\RuntimeException`,
    /// implements `ProviderExceptionInterface`).
    Provider,
    /// `\ValueError`, an `\Error` (`mb_convert_encoding()` given an
    /// encoding it does not know).
    ValueError,
    /// `\JsonException` (`json_encode()` of a message that is no UTF-8).
    Json,
    /// `\TypeError`, an `\Error`.
    TypeError,
    /// `\Error` itself (a method called on `null`).
    PhpError,
    /// A resource this port refuses instead of reading it the way PHP
    /// would (a `phar://` archive): no PHP class, stated in README.md.
    Refused,
    /// An exception of symfony/config that upstream lets through
    /// unwrapped (Filesystem's `IOException` when a file cannot be read).
    Config(Box<symfony_config::Error>),
}

impl Class {
    /// The class name, as `$e::class` gives it.
    pub fn name(&self) -> &str {
        match self {
            Self::InvalidResource => {
                "Symfony\\Component\\Translation\\Exception\\InvalidResourceException"
            }
            Self::NotFoundResource => {
                "Symfony\\Component\\Translation\\Exception\\NotFoundResourceException"
            }
            Self::InvalidArgument => {
                "Symfony\\Component\\Translation\\Exception\\InvalidArgumentException"
            }
            Self::NativeInvalidArgument => "InvalidArgumentException",
            Self::Logic => "Symfony\\Component\\Translation\\Exception\\LogicException",
            Self::Runtime => "Symfony\\Component\\Translation\\Exception\\RuntimeException",
            Self::IncompleteDsn => {
                "Symfony\\Component\\Translation\\Exception\\IncompleteDsnException"
            }
            Self::MissingRequiredOption => {
                "Symfony\\Component\\Translation\\Exception\\MissingRequiredOptionException"
            }
            Self::UnsupportedScheme => {
                "Symfony\\Component\\Translation\\Exception\\UnsupportedSchemeException"
            }
            Self::Provider => "Symfony\\Component\\Translation\\Exception\\ProviderException",
            Self::ValueError => "ValueError",
            Self::Json => "JsonException",
            Self::TypeError => "TypeError",
            Self::PhpError => "Error",
            Self::Refused => "(refused)",
            Self::Config(e) => e.class().name(),
        }
    }

    /// `instanceof \InvalidArgumentException`.
    pub fn is_invalid_argument(&self) -> bool {
        matches!(
            self,
            Self::InvalidResource
                | Self::NotFoundResource
                | Self::InvalidArgument
                | Self::NativeInvalidArgument
                | Self::IncompleteDsn
                | Self::MissingRequiredOption
        )
    }

    /// `instanceof ExceptionInterface`.
    pub fn is_translation_exception(&self) -> bool {
        matches!(
            self,
            Self::InvalidResource
                | Self::NotFoundResource
                | Self::InvalidArgument
                | Self::Logic
                | Self::Runtime
                | Self::IncompleteDsn
                | Self::MissingRequiredOption
                | Self::UnsupportedScheme
                | Self::Provider
        )
    }
}

/// The exception an [`Error`] wraps (`getPrevious()`).
#[derive(Clone, Debug, PartialEq)]
pub enum Previous {
    Translation(Box<Error>),
    /// symfony/config's `XmlUtils` exceptions, which the XLIFF loader wraps.
    Config(symfony_config::Error),
}

/// A thrown exception or error.
#[derive(Clone, Debug, PartialEq)]
pub struct Error {
    class: Class,
    message: Vec<u8>,
    code: i64,
    previous: Option<Box<Previous>>,
}

impl Error {
    pub fn new(class: Class, message: impl Into<Vec<u8>>) -> Self {
        Self {
            class,
            message: message.into(),
            code: 0,
            previous: None,
        }
    }

    /// The error of a thrown PHP exception (without its previous one).
    pub fn from_thrown(thrown: &php2rs_compatibility_tools::value::Thrown) -> Self {
        let class = [
            Class::InvalidResource,
            Class::NotFoundResource,
            Class::InvalidArgument,
            Class::NativeInvalidArgument,
            Class::Logic,
            Class::Runtime,
            Class::IncompleteDsn,
            Class::MissingRequiredOption,
            Class::UnsupportedScheme,
            Class::Provider,
            Class::ValueError,
            Class::TypeError,
            Class::PhpError,
        ]
        .into_iter()
        .find(|class| class.name() == thrown.class)
        .unwrap_or_else(|| {
            Class::Config(Box::new(symfony_config::Error::new(
                symfony_config::Class::Other {
                    class: thrown.class.clone(),
                    exception: !thrown.class.ends_with("Error"),
                },
                thrown.message.as_bytes(),
            )))
        });
        Self {
            class,
            message: thrown.message.as_bytes().to_vec(),
            code: thrown.code,
            previous: None,
        }
    }

    /// `new $class($message, $code, $previous)`.
    pub fn with_previous(
        class: Class,
        message: impl Into<Vec<u8>>,
        code: i64,
        previous: Previous,
    ) -> Self {
        Self {
            class,
            message: message.into(),
            code,
            previous: Some(Box::new(previous)),
        }
    }

    pub fn class(&self) -> &Class {
        &self.class
    }

    pub fn get_message(&self) -> &[u8] {
        &self.message
    }

    pub fn get_code(&self) -> i64 {
        self.code
    }

    pub fn get_previous(&self) -> Option<&Previous> {
        self.previous.as_deref()
    }

    /// The exception as a thrown PHP value, its previous ones chained.
    pub fn to_thrown(&self) -> php2rs_compatibility_tools::value::Thrown {
        let mut thrown = php2rs_compatibility_tools::value::Thrown::new(
            self.class.name(),
            self.message.as_slice(),
            self.code,
        );
        thrown.previous = self.previous.as_deref().map(|previous| {
            Box::new(match previous {
                Previous::Translation(e) => e.to_thrown(),
                Previous::Config(e) => php2rs_compatibility_tools::value::Thrown::new(
                    e.class().name(),
                    e.get_message(),
                    e.get_code(),
                ),
            })
        });
        thrown
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: {}",
            self.class.name(),
            String::from_utf8_lossy(&self.message)
        )
    }
}

impl std::error::Error for Error {}

/// `new IncompleteDsnException($message, $dsn)`: the message, after
/// `Invalid "$dsn" provider DSN: ` when a DSN is given.
pub fn incomplete_dsn(message: &str, dsn: Option<&str>) -> Error {
    incomplete(Class::IncompleteDsn, message, dsn)
}

/// `new MissingRequiredOptionException($option, $dsn)`.
pub fn missing_required_option(option: &str, dsn: Option<&str>) -> Error {
    incomplete(
        Class::MissingRequiredOption,
        &format!("The option \"{option}\" is required but missing."),
        dsn,
    )
}

fn incomplete(class: Class, message: &str, dsn: Option<&str>) -> Error {
    match dsn.filter(|dsn| !dsn.is_empty() && *dsn != "0") {
        Some(dsn) => Error::new(class, format!("Invalid \"{dsn}\" provider DSN: {message}")),
        None => Error::new(class, message),
    }
}

/// `ProviderException`: an exception of a translation provider, with the
/// HTTP response it was thrown for.
///
/// Upstream's response is a `Symfony\Contracts\HttpClient\ResponseInterface`;
/// here it is the PHP object whose `getInfo('debug')` gives the debug
/// text (symfony-http-client depends, through symfony-http-kernel, on
/// crates that depend on this one).
#[derive(Clone, Debug)]
pub struct ProviderException {
    error: Error,
    response: php2rs_compatibility_tools::value::Object,
    debug: Vec<u8>,
}

impl ProviderException {
    /// `new ProviderException($message, $response, $code)`.
    pub fn new(
        message: impl Into<Vec<u8>>,
        response: php2rs_compatibility_tools::value::Object,
        code: i64,
    ) -> Self {
        let debug = response
            .call_method(
                "getInfo",
                &[php2rs_compatibility_tools::value::Value::from("debug")],
            )
            .and_then(Result::ok)
            .and_then(|debug| match debug {
                php2rs_compatibility_tools::value::Value::Null => None,
                debug => debug.to_php_string(),
            })
            .map_or_else(Vec::new, |debug| debug.as_bytes().to_vec());
        let mut error = Error::new(Class::Provider, message);
        error.code = code;
        Self {
            error,
            response,
            debug,
        }
    }

    /// `getResponse()`.
    pub const fn get_response(&self) -> &php2rs_compatibility_tools::value::Object {
        &self.response
    }

    /// `getDebug()`.
    pub fn get_debug(&self) -> &[u8] {
        &self.debug
    }

    /// The exception, as the crate's error.
    pub const fn error(&self) -> &Error {
        &self.error
    }

    /// The exception as a thrown PHP value; its response and debug text
    /// are the properties `response` and `debug`.
    pub fn to_thrown(&self) -> php2rs_compatibility_tools::value::Thrown {
        let mut thrown = self.error.to_thrown();
        thrown.properties.insert(
            "response",
            php2rs_compatibility_tools::value::Value::Object(std::sync::Arc::clone(&self.response)),
        );
        thrown.properties.insert(
            "debug",
            php2rs_compatibility_tools::value::Value::String(self.debug.as_slice().into()),
        );
        thrown
    }
}
