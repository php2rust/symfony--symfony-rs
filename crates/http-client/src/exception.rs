//! Port of the exceptions of symfony/http-client: `InvalidArgumentException`,
//! `TransportException`, `TimeoutException`, `JsonException`,
//! `EventSourceException`, `BlockedHostException`, `ChunkCacheItemNotFoundException`, `HarEntryNotFoundException`, and `ClientException`, `RedirectionException`
//! and `ServerException` with `HttpExceptionTrait`'s message.
//!
//! An [`Exception`] is a concrete class (its [`Kind`]), a message, a code,
//! the previous exception and, for an HTTP exception, the response. Other
//! throwables (a `\RuntimeException` that a mock body throws, a PHP
//! engine error) are [`Kind::Other`] with their class name.
//!
//! Upstream: symfony/http-client Exception/InvalidArgumentException.php Exception/TransportException.php Exception/TimeoutException.php Exception/JsonException.php Exception/EventSourceException.php Exception/BlockedHostException.php Exception/ChunkCacheItemNotFoundException.php Exception/HarEntryNotFoundException.php Exception/ClientException.php Exception/RedirectionException.php Exception/ServerException.php Exception/HttpExceptionTrait.php

use std::fmt;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_http_client_contracts::exception::ExceptionInterface;

use crate::contracts::Response;

/// The class of an [`Exception`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// `InvalidArgumentException` (extends `\InvalidArgumentException`).
    InvalidArgument,
    /// `TransportException` (extends `\RuntimeException`).
    Transport,
    /// `TimeoutException` (extends `TransportException`).
    Timeout,
    /// `ChunkCacheItemNotFoundException` (extends `TransportException`):
    /// `CachingHttpClient` misses a cached chunk of a response.
    ChunkCacheItemNotFound,
    /// `BlockedHostException` (extends `TransportException`): the host of a
    /// request, or its IP, is blocked.
    BlockedHost,
    /// `HarEntryNotFoundException` (extends `TransportException`): a HAR
    /// file has no response for a request.
    HarEntryNotFound,
    /// `JsonException` (extends `\JsonException`).
    Json,
    /// `EventSourceException` (extends `\RuntimeException`).
    EventSource,
    /// `ClientException`: a 4xx response.
    Client,
    /// `RedirectionException`: a 3xx response.
    Redirection,
    /// `ServerException`: a 5xx response.
    Server,
    /// Any other throwable, by its fully qualified class name.
    Other(String),
}

const NAMESPACE: &str = "Symfony\\Component\\HttpClient\\Exception\\";

impl Kind {
    /// The short class name of the component's classes.
    const fn short_name(&self) -> Option<&'static str> {
        Some(match self {
            Self::InvalidArgument => "InvalidArgumentException",
            Self::Transport => "TransportException",
            Self::Timeout => "TimeoutException",
            Self::ChunkCacheItemNotFound => "ChunkCacheItemNotFoundException",
            Self::BlockedHost => "BlockedHostException",
            Self::HarEntryNotFound => "HarEntryNotFoundException",
            Self::Json => "JsonException",
            Self::EventSource => "EventSourceException",
            Self::Client => "ClientException",
            Self::Redirection => "RedirectionException",
            Self::Server => "ServerException",
            Self::Other(_) => return None,
        })
    }

    /// The fully qualified class name of the component's classes.
    const fn full_name(&self) -> Option<&'static str> {
        Some(match self {
            Self::InvalidArgument => {
                "Symfony\\Component\\HttpClient\\Exception\\InvalidArgumentException"
            }
            Self::Transport => "Symfony\\Component\\HttpClient\\Exception\\TransportException",
            Self::Timeout => "Symfony\\Component\\HttpClient\\Exception\\TimeoutException",
            Self::ChunkCacheItemNotFound => {
                "Symfony\\Component\\HttpClient\\Exception\\ChunkCacheItemNotFoundException"
            }
            Self::BlockedHost => "Symfony\\Component\\HttpClient\\Exception\\BlockedHostException",
            Self::HarEntryNotFound => {
                "Symfony\\Component\\HttpClient\\Exception\\HarEntryNotFoundException"
            }
            Self::Json => "Symfony\\Component\\HttpClient\\Exception\\JsonException",
            Self::EventSource => "Symfony\\Component\\HttpClient\\Exception\\EventSourceException",
            Self::Client => "Symfony\\Component\\HttpClient\\Exception\\ClientException",
            Self::Redirection => "Symfony\\Component\\HttpClient\\Exception\\RedirectionException",
            Self::Server => "Symfony\\Component\\HttpClient\\Exception\\ServerException",
            Self::Other(_) => return None,
        })
    }

    /// The fully qualified class name.
    pub fn class(&self) -> String {
        match (self, self.short_name()) {
            (_, Some(short)) => format!("{NAMESPACE}{short}"),
            (Self::Other(class), None) => class.clone(),
            (_, None) => String::new(),
        }
    }

    /// The contract interface the class implements.
    pub const fn interface(&self) -> Option<ExceptionInterface> {
        Some(match self {
            Self::InvalidArgument
            | Self::Transport
            | Self::ChunkCacheItemNotFound
            | Self::BlockedHost
            | Self::HarEntryNotFound => ExceptionInterface::Transport,
            Self::Timeout => ExceptionInterface::Timeout,
            Self::Json | Self::EventSource => ExceptionInterface::Decoding,
            Self::Client => ExceptionInterface::Client,
            Self::Redirection => ExceptionInterface::Redirection,
            Self::Server => ExceptionInterface::Server,
            Self::Other(_) => return None,
        })
    }

    /// The PHP parent classes, nearest first.
    fn parents(&self) -> &'static [&'static str] {
        match self {
            Self::InvalidArgument => &["InvalidArgumentException", "LogicException", "Exception"],
            Self::Transport
            | Self::EventSource
            | Self::Client
            | Self::Redirection
            | Self::Server => &["RuntimeException", "Exception"],
            Self::Timeout
            | Self::ChunkCacheItemNotFound
            | Self::BlockedHost
            | Self::HarEntryNotFound => &[
                "Symfony\\Component\\HttpClient\\Exception\\TransportException",
                "RuntimeException",
                "Exception",
            ],
            Self::Json => &["JsonException", "Exception"],
            Self::Other(class) => match class.as_str() {
                "RuntimeException" | "LogicException" | "InvalidArgumentException" => {
                    &["Exception"]
                }
                _ => &[],
            },
        }
    }
}

/// An exception of the component, or one that passes through it.
#[derive(Clone)]
pub struct Exception {
    kind: Kind,
    message: PhpString,
    code: i64,
    previous: Option<Box<Self>>,
    response: Option<Response>,
}

/// The result of the component's operations.
pub type Result<T, E = Exception> = std::result::Result<T, E>;

impl Exception {
    /// An exception of class `kind`.
    pub fn new(kind: Kind, message: impl Into<PhpString>) -> Self {
        Self {
            kind,
            message: message.into(),
            code: 0,
            previous: None,
            response: None,
        }
    }

    /// An `InvalidArgumentException`.
    pub fn invalid_argument(message: impl Into<PhpString>) -> Self {
        Self::new(Kind::InvalidArgument, message)
    }

    /// A `TransportException`.
    pub fn transport(message: impl Into<PhpString>) -> Self {
        Self::new(Kind::Transport, message)
    }

    /// A `TimeoutException`.
    pub fn timeout(message: impl Into<PhpString>) -> Self {
        Self::new(Kind::Timeout, message)
    }

    /// A `JsonException` with its code.
    pub fn json(message: impl Into<PhpString>, code: i64) -> Self {
        Self::new(Kind::Json, message).with_code(code)
    }

    /// A throwable of another class, such as `RuntimeException`.
    pub fn other(class: impl Into<String>, message: impl Into<PhpString>) -> Self {
        Self::new(Kind::Other(class.into()), message)
    }

    /// The same exception with code `code`.
    #[must_use]
    pub fn with_code(mut self, code: i64) -> Self {
        self.code = code;
        self
    }

    /// The same exception with `previous` as its previous exception.
    #[must_use]
    pub fn with_previous(mut self, previous: Self) -> Self {
        self.previous = Some(Box::new(previous));
        self
    }

    /// `HttpExceptionTrait::__construct($response, $getErrorBody)`: a
    /// `ClientException`, `RedirectionException` or `ServerException`
    /// (`kind`) for `response`, with the status line or the API error
    /// fields of a JSON body as its message. `error_body` gives the body
    /// (`getErrorBody()`); without it, `getContent(false)` is read.
    pub fn http(kind: Kind, response: Response, error_body: Option<&dyn Fn() -> Vec<u8>>) -> Self {
        let code = match response.get_info(Some("http_code")) {
            Value::Int(code) => code,
            other => php2rs_compatibility_tools::value::numeric::int_cast(&other),
        };
        let url = response
            .get_info(Some("url"))
            .to_php_string()
            .unwrap_or_default();
        let url = url.as_bytes();
        let mut message = format!("HTTP {code} returned for \"").into_bytes();
        message.extend_from_slice(url);
        message.extend_from_slice(b"\".");
        let mut http_code_found = false;
        let mut is_json = false;

        let headers = match response.get_info(Some("response_headers")) {
            Value::Array(headers) => headers,
            _ => php2rs_compatibility_tools::value::PhpArray::new(),
        };
        let lines: Vec<Vec<u8>> = headers
            .values()
            .filter_map(Value::as_string)
            .map(|h| h.as_bytes().to_vec())
            .collect();
        for h in lines.iter().rev() {
            if h.starts_with(b"HTTP/") {
                if http_code_found {
                    break;
                }
                message = [&h[..], b" returned for \"", url, b"\"."].concat();
                http_code_found = true;
            }
            if h.len() >= 13 && h[..13].eq_ignore_ascii_case(b"content-type:") {
                if has_json_word(h) {
                    is_json = true;
                }
                if http_code_found {
                    break;
                }
            }
        }

        // Try to guess a better error message using common API error formats
        // The MIME type isn't explicitly checked because some formats inherit from others
        // Ex: JSON:API follows RFC 7807 semantics, Hydra can be used in any JSON-LD-compatible format
        if is_json {
            let body = match error_body {
                Some(get) => get(),
                None => response
                    .get_content(false)
                    .map_or_else(|_| Vec::new(), |c| c.as_bytes().to_vec()),
            };
            if let Some(better) = api_error_message(&body) {
                message = better;
            }
        }

        Self {
            kind,
            message: message.into(),
            code,
            previous: None,
            response: Some(response),
        }
    }

    /// The class.
    pub const fn kind(&self) -> &Kind {
        &self.kind
    }

    /// The class, fully qualified.
    pub fn class(&self) -> String {
        self.kind.class()
    }

    /// `getMessage()`.
    pub const fn message(&self) -> &PhpString {
        &self.message
    }

    /// `getCode()`.
    pub const fn code(&self) -> i64 {
        self.code
    }

    /// `getPrevious()`.
    pub fn previous(&self) -> Option<&Self> {
        self.previous.as_deref()
    }

    /// `getResponse()`, for an HTTP exception.
    pub const fn response(&self) -> Option<&Response> {
        self.response.as_ref()
    }

    /// The contract interface the class implements, if any.
    pub const fn interface(&self) -> Option<ExceptionInterface> {
        self.kind.interface()
    }

    /// `instanceof $class`, for the class itself, its PHP parents and the
    /// contract interfaces.
    pub fn is_a(&self, class: &str) -> bool {
        let class = class.strip_prefix('\\').unwrap_or(class);
        class == self.class()
            || class == "Throwable"
            || self.kind.parents().contains(&class)
            || self.interface().is_some_and(|i| i.is_a(class))
    }

    /// The class, its PHP parents and the contract interfaces: every name
    /// that [`Exception::is_a`] accepts, the class first.
    pub fn ancestry(&self) -> Vec<String> {
        let interfaces = [
            "DecodingExceptionInterface",
            "TimeoutExceptionInterface",
            "TransportExceptionInterface",
            "ClientExceptionInterface",
            "RedirectionExceptionInterface",
            "ServerExceptionInterface",
            "HttpExceptionInterface",
            "ExceptionInterface",
        ]
        .map(|name| format!("Symfony\\Contracts\\HttpClient\\Exception\\{name}"))
        .into_iter()
        .filter(|name| self.is_a(name));
        std::iter::once(self.class())
            .chain(self.kind.parents().iter().map(|&name| name.to_owned()))
            .chain(interfaces)
            .chain(std::iter::once("Throwable".to_owned()))
            .collect()
    }

    /// The exception as a thrown PHP value, its previous ones chained.
    pub fn to_thrown(&self) -> Thrown {
        let mut thrown = Thrown::new(self.class(), self.message.clone(), self.code);
        thrown.previous = self
            .previous
            .as_deref()
            .map(|previous| Box::new(previous.to_thrown()));
        thrown
    }

    /// A PHP `\Error` (thrown through the event loop as it is).
    pub fn is_error(&self) -> bool {
        matches!(&self.kind, Kind::Other(class) if class.ends_with("Error"))
    }
}

/// `preg_match('/\bjson\b/i', $h)`.
fn has_json_word(h: &[u8]) -> bool {
    let word = |b: Option<&u8>| b.is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_');
    let lower = h.to_ascii_lowercase();
    lower.windows(4).enumerate().any(|(i, w)| {
        w == b"json"
            && !word(i.checked_sub(1).and_then(|p| lower.get(p)))
            && !word(lower.get(i + 4))
    })
}

/// The message Hydra, RFC 7807 or JSON:API error fields make, if the body
/// has them.
fn api_error_message(body: &[u8]) -> Option<Vec<u8>> {
    let Ok(Value::Array(body)) =
        php2rs_compatibility_tools::value::json::decode_assoc(body, 512, false)
    else {
        return None;
    };
    if body.is_empty() {
        return None;
    }
    let field = |name: &str| body.get(&Key::from(name)).filter(|v| !v.is_null());
    let text = |v: Option<&Value>| {
        v.and_then(Value::to_php_string)
            .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
    };
    let is_scalar = |v: Option<&Value>| {
        v.is_none_or(|v| {
            matches!(
                v,
                Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
            )
        })
    };
    let join = |title: Option<&Value>, detail: Option<&Value>| {
        let separator: &[u8] = if title.is_some() && detail.is_some() {
            b"\n\n"
        } else {
            b""
        };
        [text(title), separator.to_vec(), text(detail)].concat()
    };

    let (hydra_title, hydra_description) = (field("hydra:title"), field("hydra:description"));
    if hydra_title.is_some() || hydra_description.is_some() {
        // see http://www.hydra-cg.com/spec/latest/core/#description-of-http-status-codes-and-errors
        return Some(join(hydra_title, hydra_description));
    }
    let (title, detail) = (field("title"), field("detail"));
    if (title.is_some() || detail.is_some()) && is_scalar(title) && is_scalar(detail) {
        // see RFC 7807 and https://jsonapi.org/format/#error-objects
        return Some(join(title, detail));
    }
    None
}

impl fmt::Debug for Exception {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Exception")
            .field("class", &self.class())
            .field("message", &self.message)
            .field("code", &self.code)
            .field("previous", &self.previous)
            .finish_non_exhaustive()
    }
}

/// Class, message, code and previous exception; the response is not
/// compared.
impl PartialEq for Exception {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
            && self.message == other.message
            && self.code == other.code
            && self.previous == other.previous
    }
}

impl fmt::Display for Exception {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class(), self.message)
    }
}

impl std::error::Error for Exception {}

impl Exception {
    /// The exception as php-value's `Thrown` (class, message, code and
    /// previous exceptions), for a php-value stream function that lets it
    /// through.
    pub fn into_thrown(self) -> Thrown {
        let mut thrown = Thrown::new(self.class(), self.message, self.code);
        thrown.previous = self.previous.map(|p| Box::new(p.into_thrown()));
        thrown
    }
}

impl From<Thrown> for Exception {
    fn from(thrown: Thrown) -> Self {
        let mut exception = Self::other(thrown.class, thrown.message).with_code(thrown.code);
        if let Some(previous) = thrown.previous {
            exception = exception.with_previous(Self::from(*previous));
        }
        exception
    }
}

/// The exception as a PHP object, for code that passes exceptions around
/// as values (a promise rejected with it, the `$previous` of another
/// exception).
impl PhpObject for Exception {
    fn class(&self) -> &str {
        match &self.kind {
            Kind::Other(class) => class,
            kind => kind.full_name().unwrap_or_default(),
        }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.is_a(class)
    }

    fn methods(&self) -> Vec<String> {
        ["getMessage", "getCode", "getPrevious"]
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "getmessage" => Some(Ok(Value::String(self.message.clone()))),
            "getcode" => Some(Ok(Value::Int(self.code))),
            "getprevious" => Some(Ok(self
                .previous
                .as_deref()
                .map_or(Value::Null, |p| p.clone().into_value()))),
            _ => None,
        }
    }
}

impl Exception {
    /// The exception as a PHP object.
    pub fn into_value(self) -> Value {
        Value::new_object(self)
    }

    /// The exception a PHP object holds, if it is one.
    pub fn from_value(value: &Value) -> Option<&Self> {
        value.as_object()?.downcast_ref()
    }
}
