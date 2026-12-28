//! The exceptions of symfony/webhook, and [`Error`]: one of them or what
//! another component throws through webhook code.
//!
//! Upstream: symfony/webhook Exception/ExceptionInterface.php Exception/InvalidArgumentException.php Exception/LogicException.php Exception/RejectWebhookException.php Exception/RuntimeException.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Thrown};
use symfony_messenger::exception::Throwable;

/// `Symfony\Component\Webhook\Exception\ExceptionInterface`.
pub const EXCEPTION_INTERFACE: &str = "Symfony\\Component\\Webhook\\Exception\\ExceptionInterface";

/// `Symfony\Component\HttpKernel\Exception\HttpException`.
const HTTP_EXCEPTION: &str = "Symfony\\Component\\HttpKernel\\Exception\\HttpException";

/// `Symfony\Component\HttpKernel\Exception\HttpExceptionInterface`.
const HTTP_EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\Exception\\HttpExceptionInterface";

/// The class of an [`Exception`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExceptionClass {
    /// `Exception\InvalidArgumentException`.
    InvalidArgument,
    /// `Exception\LogicException`.
    Logic,
    /// `Exception\RejectWebhookException` (an http-kernel `HttpException`).
    RejectWebhook,
    /// `Exception\RuntimeException`.
    Runtime,
}

impl ExceptionClass {
    /// The full class name, as `$e::class` gives it.
    pub fn name(self) -> &'static str {
        match self {
            Self::InvalidArgument => {
                "Symfony\\Component\\Webhook\\Exception\\InvalidArgumentException"
            }
            Self::Logic => "Symfony\\Component\\Webhook\\Exception\\LogicException",
            Self::RejectWebhook => "Symfony\\Component\\Webhook\\Exception\\RejectWebhookException",
            Self::Runtime => "Symfony\\Component\\Webhook\\Exception\\RuntimeException",
        }
    }

    /// The parent classes and interfaces, nearest first.
    pub fn parents(self) -> &'static [&'static str] {
        match self {
            Self::InvalidArgument => &[
                EXCEPTION_INTERFACE,
                "InvalidArgumentException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::Logic => &[
                EXCEPTION_INTERFACE,
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::RejectWebhook => &[
                HTTP_EXCEPTION,
                HTTP_EXCEPTION_INTERFACE,
                "RuntimeException",
                "Exception",
                "Throwable",
            ],
            Self::Runtime => &[
                EXCEPTION_INTERFACE,
                "RuntimeException",
                "Exception",
                "Throwable",
            ],
        }
    }
}

/// A webhook exception, with what it wraps (`getPrevious()`).
#[derive(Clone)]
pub struct Exception {
    class: ExceptionClass,
    message: String,
    status_code: i64,
    headers: PhpArray,
    previous: Option<Arc<dyn std::error::Error + Send + Sync>>,
}

impl Exception {
    /// `new $class($message)`.
    pub fn new(class: ExceptionClass, message: impl Into<String>) -> Self {
        Self {
            class,
            message: message.into(),
            status_code: 0,
            headers: PhpArray::new(),
            previous: None,
        }
    }

    /// `new RejectWebhookException($statusCode, $message)`.
    pub fn reject(status_code: i64, message: impl Into<String>) -> Self {
        Self {
            status_code,
            ..Self::new(ExceptionClass::RejectWebhook, message)
        }
    }

    /// The same exception with `previous` as `getPrevious()`.
    #[must_use]
    pub fn with_previous(mut self, previous: Arc<dyn std::error::Error + Send + Sync>) -> Self {
        self.previous = Some(previous);
        self
    }

    /// The same `RejectWebhookException` with response headers.
    #[must_use]
    pub fn with_headers(mut self, headers: PhpArray) -> Self {
        self.headers = headers;
        self
    }

    /// `$e::class`.
    pub fn class(&self) -> ExceptionClass {
        self.class
    }

    /// `getMessage()`.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// `getStatusCode()` of a `RejectWebhookException` (0 for the others).
    pub fn get_status_code(&self) -> i64 {
        self.status_code
    }

    /// `getHeaders()` of a `RejectWebhookException`.
    pub fn get_headers(&self) -> &PhpArray {
        &self.headers
    }

    /// `getPrevious()`.
    pub fn previous(&self) -> Option<&Arc<dyn std::error::Error + Send + Sync>> {
        self.previous.as_ref()
    }

    /// `$e instanceof $class` (a leading `\` is ignored, case is not).
    pub fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.class.name().eq_ignore_ascii_case(class)
            || self
                .class
                .parents()
                .iter()
                .any(|parent| parent.eq_ignore_ascii_case(class))
    }
}

impl fmt::Debug for Exception {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Exception")
            .field("class", &self.class.name())
            .field("message", &self.message)
            .field("status_code", &self.status_code)
            .field("previous", &self.previous.as_ref().map(ToString::to_string))
            .finish_non_exhaustive()
    }
}

impl fmt::Display for Exception {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Exception {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.previous
            .as_deref()
            .map(|e| e as &(dyn std::error::Error + 'static))
    }
}

/// What webhook code throws: a webhook exception, or what another
/// component threw through it.
#[derive(Clone, Debug)]
pub enum Error {
    /// A webhook exception.
    Webhook(Exception),
    /// What http-foundation throws (`toArray()`, `getContent()`, a new
    /// `Response`).
    HttpFoundation(symfony_http_foundation::exception::Error),
    /// What a request matcher throws.
    Matcher(Arc<dyn std::error::Error + Send + Sync>),
    /// What the HTTP client throws.
    HttpClient(symfony_http_client::exception::Exception),
    /// What the serializer throws.
    Serializer(symfony_serializer::Error),
    /// What the message bus or a consumer throws.
    Messenger(Throwable),
    /// One of PHP's own errors (`\JsonException`, `\ValueError`).
    Php(Thrown),
    /// What a bridge's own code throws through its request parser (a
    /// mailer or notifier exception), with its class name and message.
    Bridge {
        /// Its class.
        class: String,
        /// `getMessage()`.
        message: String,
        /// The exception.
        error: Arc<dyn std::error::Error + Send + Sync>,
    },
}

impl Error {
    /// `getMessage()`.
    pub fn message(&self) -> String {
        match self {
            Self::Webhook(e) => e.message().to_owned(),
            Self::HttpFoundation(e) => String::from_utf8_lossy(e.message().as_bytes()).into_owned(),
            Self::Matcher(e) => e.to_string(),
            Self::HttpClient(e) => e.to_string(),
            Self::Serializer(e) => e.message.clone(),
            Self::Messenger(e) => String::from_utf8_lossy(e.message().as_bytes()).into_owned(),
            Self::Php(e) => String::from_utf8_lossy(e.message.as_bytes()).into_owned(),
            Self::Bridge { message, .. } => message.clone(),
        }
    }

    /// A bridge's own exception of class `class`, with its message (see
    /// [`Error::Bridge`]).
    pub fn bridge(
        class: impl Into<String>,
        message: impl Into<String>,
        error: impl std::error::Error + Send + Sync + 'static,
    ) -> Self {
        Self::Bridge {
            class: class.into(),
            message: message.into(),
            error: Arc::new(error),
        }
    }

    /// The webhook exception, if it is one.
    pub fn as_webhook(&self) -> Option<&Exception> {
        match self {
            Self::Webhook(e) => Some(e),
            _ => None,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for Error {}

impl From<Exception> for Error {
    fn from(e: Exception) -> Self {
        Self::Webhook(e)
    }
}

impl From<symfony_http_foundation::exception::Error> for Error {
    fn from(e: symfony_http_foundation::exception::Error) -> Self {
        Self::HttpFoundation(e)
    }
}

impl From<symfony_http_client::exception::Exception> for Error {
    fn from(e: symfony_http_client::exception::Exception) -> Self {
        Self::HttpClient(e)
    }
}

impl From<symfony_serializer::Error> for Error {
    fn from(e: symfony_serializer::Error) -> Self {
        Self::Serializer(e)
    }
}

impl From<Thrown> for Error {
    fn from(e: Thrown) -> Self {
        Self::Php(e)
    }
}

/// `Result` with what webhook code throws.
pub type Result<T> = std::result::Result<T, Error>;
