//! Port of Symfony\Component\Mailer\Exception\ExceptionInterface.php,
//! InvalidArgumentException.php, LogicException.php, RuntimeException.php,
//! TransportException.php, TransportExceptionInterface.php,
//! UnexpectedResponseException.php, IncompleteDsnException.php and
//! UnsupportedSchemeException.php: the exceptions of the component.
//!
//! One error type carries the class PHP would throw, so callers can test
//! it as `catch`/`instanceof` would ([`Error::is_a`]). A transport
//! exception keeps its debug text (`getDebug()`/`appendDebug()`). An error
//! of another library (a mime exception, what an event listener threw)
//! keeps its own class name. Messages are upstream's.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Exception/ExceptionInterface.php Exception/InvalidArgumentException.php Exception/LogicException.php Exception/RuntimeException.php Exception/TransportException.php Exception/TransportExceptionInterface.php Exception/UnexpectedResponseException.php Exception/IncompleteDsnException.php Exception/UnsupportedSchemeException.php Exception/HttpTransportException.php

use std::fmt;
use std::fmt::Write as _;
use std::sync::Arc;

use crate::transport::dsn::Dsn;

/// `ExceptionInterface::class`.
pub const EXCEPTION_INTERFACE: &str = "Symfony\\Component\\Mailer\\Exception\\ExceptionInterface";
/// `TransportExceptionInterface::class`.
pub const TRANSPORT_EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\Mailer\\Exception\\TransportExceptionInterface";

/// The exception classes this crate throws, and a class of another
/// library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Class {
    /// `Symfony\Component\Mailer\Exception\InvalidArgumentException`.
    InvalidArgument,
    /// `Symfony\Component\Mailer\Exception\IncompleteDsnException`.
    IncompleteDsn,
    /// `Symfony\Component\Mailer\Exception\LogicException`.
    Logic,
    /// `Symfony\Component\Mailer\Exception\UnsupportedSchemeException`.
    UnsupportedScheme,
    /// `Symfony\Component\Mailer\Exception\RuntimeException`.
    Runtime,
    /// `Symfony\Component\Mailer\Exception\TransportException`.
    Transport,
    /// `Symfony\Component\Mailer\Exception\UnexpectedResponseException`.
    UnexpectedResponse,
    /// `Symfony\Component\Mailer\Exception\HttpTransportException`.
    HttpTransport,
    /// A class of another library, with its ancestry (itself first).
    Other(Vec<String>),
}

impl Class {
    /// The class name.
    pub fn name(&self) -> &str {
        match self {
            Self::Other(ancestry) => ancestry.first().map_or("Throwable", String::as_str),
            class => class.ancestry_static()[0],
        }
    }

    fn ancestry_static(&self) -> &'static [&'static str] {
        match self {
            Self::InvalidArgument => &[
                "Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException",
                EXCEPTION_INTERFACE,
                "InvalidArgumentException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::IncompleteDsn => &[
                "Symfony\\Component\\Mailer\\Exception\\IncompleteDsnException",
                "Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException",
                EXCEPTION_INTERFACE,
                "InvalidArgumentException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::Logic => &[
                "Symfony\\Component\\Mailer\\Exception\\LogicException",
                EXCEPTION_INTERFACE,
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::UnsupportedScheme => &[
                "Symfony\\Component\\Mailer\\Exception\\UnsupportedSchemeException",
                "Symfony\\Component\\Mailer\\Exception\\LogicException",
                EXCEPTION_INTERFACE,
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::Runtime => &[
                "Symfony\\Component\\Mailer\\Exception\\RuntimeException",
                EXCEPTION_INTERFACE,
                "RuntimeException",
                "Exception",
                "Throwable",
            ],
            Self::Transport => &[
                "Symfony\\Component\\Mailer\\Exception\\TransportException",
                "Symfony\\Component\\Mailer\\Exception\\RuntimeException",
                TRANSPORT_EXCEPTION_INTERFACE,
                EXCEPTION_INTERFACE,
                "RuntimeException",
                "Exception",
                "Throwable",
            ],
            Self::UnexpectedResponse => &[
                "Symfony\\Component\\Mailer\\Exception\\UnexpectedResponseException",
                "Symfony\\Component\\Mailer\\Exception\\TransportException",
                "Symfony\\Component\\Mailer\\Exception\\RuntimeException",
                TRANSPORT_EXCEPTION_INTERFACE,
                EXCEPTION_INTERFACE,
                "RuntimeException",
                "Exception",
                "Throwable",
            ],
            Self::HttpTransport => &[
                "Symfony\\Component\\Mailer\\Exception\\HttpTransportException",
                "Symfony\\Component\\Mailer\\Exception\\TransportException",
                "Symfony\\Component\\Mailer\\Exception\\RuntimeException",
                TRANSPORT_EXCEPTION_INTERFACE,
                EXCEPTION_INTERFACE,
                "RuntimeException",
                "Exception",
                "Throwable",
            ],
            Self::Other(_) => &[],
        }
    }

    /// Whether the class is `class` or extends or implements it.
    pub fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        match self {
            Self::Other(ancestry) => ancestry.iter().any(|c| c.eq_ignore_ascii_case(class)),
            _ => self
                .ancestry_static()
                .iter()
                .any(|c| c.eq_ignore_ascii_case(class)),
        }
    }
}

/// The error of another library that an [`Error`] stands for.
type Original = Box<dyn std::error::Error + Send + Sync>;

/// A thrown exception.
#[derive(Debug, Clone)]
pub struct Error {
    class: Class,
    message: String,
    code: i64,
    debug: Box<str>,
    previous: Option<Arc<dyn std::error::Error + Send + Sync>>,
    /// The error of another library that this one stands for.
    original: Option<Arc<Original>>,
    /// The response of an `HttpTransportException`.
    #[cfg(feature = "http-client")]
    response: Option<symfony_http_client::Response>,
}

impl Error {
    /// `new $class($message)`.
    pub fn new(class: Class, message: impl Into<String>) -> Self {
        Self {
            class,
            message: message.into(),
            code: 0,
            debug: Box::default(),
            previous: None,
            original: None,
            #[cfg(feature = "http-client")]
            response: None,
        }
    }

    /// `new HttpTransportException($message, $response)`.
    #[cfg(feature = "http-client")]
    pub fn http_transport(
        message: impl Into<String>,
        response: symfony_http_client::Response,
    ) -> Self {
        let mut error = Self::new(Class::HttpTransport, message);
        error.response = Some(response);
        error
    }

    /// `getResponse()` of an `HttpTransportException`.
    #[cfg(feature = "http-client")]
    pub fn get_response(&self) -> Option<&symfony_http_client::Response> {
        self.response.as_ref()
    }

    /// `new TransportException($message)`.
    pub fn transport(message: impl Into<String>) -> Self {
        Self::new(Class::Transport, message)
    }

    /// `new LogicException($message)`.
    pub fn logic(message: impl Into<String>) -> Self {
        Self::new(Class::Logic, message)
    }

    /// `new InvalidArgumentException($message)`.
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new(Class::InvalidArgument, message)
    }

    /// The exception with `$code`.
    #[must_use]
    pub fn with_code(mut self, code: i64) -> Self {
        self.code = code;
        self
    }

    /// The exception with `$previous`.
    #[must_use]
    pub fn with_previous(mut self, previous: Arc<dyn std::error::Error + Send + Sync>) -> Self {
        self.previous = Some(previous);
        self
    }

    /// The exception of symfony/rate-limiter, with its class.
    #[cfg(feature = "rate-limiter")]
    pub(crate) fn from_rate_limiter(error: symfony_rate_limiter::Error) -> Self {
        let mut ancestry = vec![error.class().to_owned()];
        ancestry.extend(
            [
                "RuntimeException",
                "BadMethodCallException",
                "LogicException",
                "InvalidArgumentException",
            ]
            .into_iter()
            .filter(|class| *class != error.class() && error.is_a(class))
            .map(str::to_owned),
        );
        if error.class() != "TypeError" {
            ancestry.push("Exception".to_owned());
        }
        ancestry.push("Throwable".to_owned());
        let mut thrown = Self::new(Class::Other(ancestry), error.message());
        thrown.original = Some(Arc::new(Box::new(error)));
        thrown
    }

    /// The error object of another library that this error stands for, when
    /// it is a `T` (a `RateLimitExceededException` with its
    /// `getRetryAfter()`).
    pub fn original<T: std::error::Error + 'static>(&self) -> Option<&T> {
        self.original.as_ref()?.downcast_ref()
    }

    /// The class.
    pub fn class(&self) -> &Class {
        &self.class
    }

    /// `getMessage()`.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// `getCode()`.
    pub fn code(&self) -> i64 {
        self.code
    }

    /// `getPrevious()`.
    pub fn previous(&self) -> Option<&(dyn std::error::Error + Send + Sync)> {
        self.previous.as_deref()
    }

    /// `$e instanceof $class`.
    pub fn is_a(&self, class: &str) -> bool {
        self.class.is_a(class)
    }

    /// `$e instanceof TransportExceptionInterface`.
    pub fn is_transport_exception(&self) -> bool {
        self.is_a(TRANSPORT_EXCEPTION_INTERFACE)
    }

    /// `getDebug()` of a transport exception.
    pub fn debug(&self) -> &str {
        &self.debug
    }

    /// `appendDebug()` of a transport exception.
    pub fn append_debug(&mut self, debug: &str) {
        self.debug = format!("{}{debug}", self.debug).into();
    }

    /// `new UnsupportedSchemeException($dsn, $name, $supported)`.
    pub fn unsupported_scheme(dsn: &Dsn, name: Option<&str>, supported: &[&str]) -> Self {
        let scheme = dsn.get_scheme();
        let provider = scheme.split_once('+').map_or(scheme, |(p, _)| p);
        // `class_exists($package['class'])`: a bridge's factory throws with
        // its own name, so its class exists; the bridge of another name is
        // not known to be installed.
        if let Some(package) = bridge_package(provider)
            && name != Some(provider)
        {
            return Self::new(
                Class::UnsupportedScheme,
                format!(
                    "Unable to send emails via \"{provider}\" as the bridge is not installed. Try running \"composer require {package}\"."
                ),
            );
        }
        let mut message = format!("The \"{scheme}\" scheme is not supported");
        if let Some(name) = name.filter(|n| !n.is_empty())
            && !supported.is_empty()
        {
            let _ = write!(
                message,
                "; supported schemes for mailer \"{name}\" are: \"{}\"",
                supported.join("\", \"")
            );
        }
        message.push('.');
        Self::new(Class::UnsupportedScheme, message)
    }

    /// An error another library threw (a mime exception, a listener's
    /// error), as the error this crate passes on.
    pub fn from_throwable(error: Box<dyn std::error::Error + Send + Sync>) -> Self {
        #[cfg(feature = "http-client")]
        let error = match error.downcast::<symfony_http_client::exception::Exception>() {
            Ok(error) => {
                let message = error.message().to_string_lossy();
                return Self::new(Class::Other(error.ancestry()), message)
                    .with_previous(Arc::new(*error));
            }
            Err(error) => error,
        };
        match error.downcast::<Self>() {
            Ok(error) => *error,
            Err(error) => match error.downcast::<symfony_mime::Error>() {
                Ok(error) => (*error).into(),
                Err(error) => {
                    let message = error.to_string();
                    Self::new(Class::Other(vec!["Throwable".to_owned()]), message)
                        .with_previous(Arc::from(error))
                }
            },
        }
    }
}

/// `UnsupportedSchemeException::SCHEME_TO_PACKAGE_MAP`: the package of
/// each bridge.
fn bridge_package(provider: &str) -> Option<&'static str> {
    Some(match provider {
        "ahasend" => "symfony/aha-send-mailer",
        "azure" => "symfony/azure-mailer",
        "cloudflare" => "symfony/cloudflare-mailer",
        "brevo" => "symfony/brevo-mailer",
        "gmail" => "symfony/google-mailer",
        "infobip" => "symfony/infobip-mailer",
        "mailersend" => "symfony/mailer-send-mailer",
        "mailgun" => "symfony/mailgun-mailer",
        "mailjet" => "symfony/mailjet-mailer",
        "mailkite" => "symfony/mail-kite-mailer",
        "mailomat" => "symfony/mailomat-mailer",
        "mailpace" => "symfony/mail-pace-mailer",
        "mandrill" => "symfony/mailchimp-mailer",
        "postal" => "symfony/postal-mailer",
        "postmark" => "symfony/postmark-mailer",
        "pufferpost" => "symfony/puffer-post-mailer",
        "mailtrap" => "symfony/mailtrap-mailer",
        "microsoftgraph" => "symfony/microsoft-graph-mailer",
        "resend" => "symfony/resend-mailer",
        "scaleway" => "symfony/scaleway-mailer",
        "sendgrid" => "symfony/sendgrid-mailer",
        "ses" => "symfony/amazon-mailer",
        "sweego" => "symfony/sweego-mailer",
        "turbosmtp" => "symfony/turbo-smtp-mailer",
        "zohocpaas" => "symfony/zoho-cpaas-mailer",
        _ => return None,
    })
}

impl From<symfony_mime::Error> for Error {
    fn from(error: symfony_mime::Error) -> Self {
        let ancestry = error.ancestry().iter().map(|c| (*c).to_owned()).collect();
        Self::new(Class::Other(ancestry), error.message())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class.name(), self.message)
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.previous
            .as_deref()
            .map(|e| e as &(dyn std::error::Error + 'static))
    }
}

/// The result of a mailer call.
pub type Result<T> = std::result::Result<T, Error>;
