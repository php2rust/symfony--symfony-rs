//! Port of Symfony\Component\HttpKernel\Exception\HttpException.php,
//! HttpExceptionInterface.php, its subclasses (`AccessDenied`, `BadRequest`,
//! `Conflict`, `Gone`, `LengthRequired`, `Locked`, `MethodNotAllowed`,
//! `NotAcceptable`, `NotFound`, `PreconditionFailed`, `PreconditionRequired`,
//! `ServiceUnavailable`, `TooManyRequests`, `Unauthorized`,
//! `UnprocessableEntity`, `UnsupportedMediaType`, and those of 8.2, such as
//! `PaymentRequired` and `ConcurrentRequest`) and
//! ControllerDoesNotReturnResponseException.php; with the PHP throwables
//! the kernel tells apart (`\Error` and its subclasses, `\Exception` and
//! its subclasses).
//!
//! A [`Throwable`] is shared (`Arc`), as a PHP exception object is: the
//! kernel can hand it to a listener, keep a reference (`$this->
//! terminateException`) and rethrow the same object. [`instance_of`] is
//! `instanceof` for the classes this crate, `HttpFoundation`, `Routing` and
//! symfony/uid throw: each reports its ancestry, a class name first. Any other Rust error is an
//! `\Exception` (never an `\Error`).
//!
//! `ControllerDoesNotReturnResponseException`'s file, line and trace (the
//! controller's definition, read by reflection) are not reproduced.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Exception/HttpException.php Exception/HttpExceptionInterface.php Exception/AccessDeniedHttpException.php Exception/BadRequestHttpException.php Exception/ConflictHttpException.php Exception/GoneHttpException.php Exception/LengthRequiredHttpException.php Exception/LockedHttpException.php Exception/MethodNotAllowedHttpException.php Exception/NotAcceptableHttpException.php Exception/NotFoundHttpException.php Exception/PreconditionFailedHttpException.php Exception/PreconditionRequiredHttpException.php Exception/ServiceUnavailableHttpException.php Exception/TooManyRequestsHttpException.php Exception/UnauthorizedHttpException.php Exception/UnprocessableEntityHttpException.php Exception/UnsupportedMediaTypeHttpException.php Exception/PaymentRequiredHttpException.php Exception/RequestTimeoutHttpException.php Exception/ContentTooLargeHttpException.php Exception/RangeNotSatisfiableHttpException.php Exception/ExpectationFailedHttpException.php Exception/FailedDependencyHttpException.php Exception/TooEarlyHttpException.php Exception/UnavailableForLegalReasonsHttpException.php Exception/NotImplementedHttpException.php Exception/ConcurrentRequestHttpException.php Exception/ControllerDoesNotReturnResponseException.php Exception/NearMissValueResolverException.php Exception/ResolverNotFoundException.php Exception/UnexpectedSessionUsageException.php Exception/InvalidMetadataException.php

use std::fmt;
use std::sync::{Arc, PoisonError, RwLock};

use php2rs_compatibility_tools::value::value::new_object;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_http_foundation::exception::Error as FoundationError;

use crate::http_cache::http_cache::CacheWasLockedException;
use crate::throwable_object::ThrowableObject;

/// A PHP `\Throwable`: shared, so `===` is [`same`].
pub type Throwable = Arc<dyn std::error::Error + Send + Sync + 'static>;

/// `$a === $b` for two throwables.
pub fn same(a: &Throwable, b: &Throwable) -> bool {
    Arc::ptr_eq(a, b)
}

/// A throwable from a listener (the `EventDispatcher`'s boxed error). A
/// listener that rethrows a shared throwable boxes the `Arc` itself; that
/// one is unwrapped, so the kernel sees the same object.
pub fn from_box(error: symfony_event_dispatcher::Throwable) -> Throwable {
    match error.downcast::<Throwable>() {
        Ok(shared) => *shared,
        Err(error) => Arc::from(error),
    }
}

/// The exception itself, when http-foundation carries it in its own error
/// type: what a session handler, a session factory or a callback of a
/// response threw.
pub(crate) fn unwrap_foundation(error: Throwable) -> Throwable {
    let thrown = error
        .downcast_ref::<FoundationError>()
        .and_then(FoundationError::thrown)
        .cloned();
    thrown.map_or(error, unwrap_foundation)
}

/// Another crate's error type as the PHP throwable it is (security-core's
/// exceptions, which this crate does not know).
#[derive(Clone, Copy)]
pub struct ThrowableConversion {
    /// The throwable; `None` for an error of another type.
    pub to_thrown:
        fn(&(dyn std::error::Error + 'static)) -> Option<php2rs_compatibility_tools::value::Thrown>,
    /// `$e instanceof $class`, for an error of the type.
    pub instance_of: fn(&(dyn std::error::Error + 'static), &str) -> bool,
    /// The status code of the class's `#[WithHttpStatus]`, for an error of
    /// the type.
    pub http_status: fn(&(dyn std::error::Error + 'static)) -> Option<i64>,
}

/// The conversions [`register_throwable_conversion`] registered.
static CONVERSIONS: RwLock<Vec<ThrowableConversion>> = RwLock::new(Vec::new());

/// Registers the conversion of a crate's error type (once).
pub fn register_throwable_conversion(conversion: ThrowableConversion) {
    let mut conversions = CONVERSIONS.write().unwrap_or_else(PoisonError::into_inner);
    if !conversions
        .iter()
        .any(|known| std::ptr::fn_addr_eq(known.to_thrown, conversion.to_thrown))
    {
        conversions.push(conversion);
    }
}

/// The error types of symfony/rate-limiter and symfony/lock, which
/// `#[RateLimit]` and `#[Lock]` give a controller.
const LIMITS: [ThrowableConversion; 2] = [
    ThrowableConversion {
        to_thrown: |e| {
            let e = e.downcast_ref::<symfony_rate_limiter::Error>()?;
            Some(php2rs_compatibility_tools::value::Thrown::new(
                e.class(),
                e.message(),
                0,
            ))
        },
        instance_of: |e, class| {
            e.downcast_ref::<symfony_rate_limiter::Error>()
                .is_some_and(|e| e.is_a(class) || matches!(class, "Exception" | "Throwable"))
        },
        http_status: |_| None,
    },
    ThrowableConversion {
        to_thrown: |e| {
            let e = e.downcast_ref::<symfony_rate_limiter::LockError>()?;
            Some(php2rs_compatibility_tools::value::Thrown::new(
                e.class.as_str(),
                e.message.as_str(),
                0,
            ))
        },
        instance_of: |e, class| {
            e.downcast_ref::<symfony_rate_limiter::LockError>()
                .is_some_and(|e| e.is_a(class))
        },
        http_status: |_| None,
    },
];

/// The registered conversion of `$e`'s type, with the throwable it gives.
fn conversion_of(
    e: &(dyn std::error::Error + 'static),
) -> Option<(
    ThrowableConversion,
    php2rs_compatibility_tools::value::Thrown,
)> {
    let conversions = CONVERSIONS.read().unwrap_or_else(PoisonError::into_inner);
    LIMITS
        .iter()
        .chain(conversions.iter())
        .find_map(|conversion| Some((*conversion, (conversion.to_thrown)(e)?)))
}

/// An error of a registered type as the PHP throwable it is.
pub fn converted(
    e: &(dyn std::error::Error + 'static),
) -> Option<php2rs_compatibility_tools::value::Thrown> {
    conversion_of(e).map(|(_, thrown)| thrown)
}

/// The status code of the `#[WithHttpStatus]` attribute of `$e`'s class,
/// for an error type of another crate.
pub fn attribute_status(e: &(dyn std::error::Error + 'static)) -> Option<i64> {
    if let Some(e) = e.downcast_ref::<symfony_http_foundation::exception::Error>() {
        return match e.class() {
            symfony_http_foundation::exception::Class::ExpiredSignedUri => Some(403),
            symfony_http_foundation::exception::Class::UnsignedUri
            | symfony_http_foundation::exception::Class::UnverifiedSignedUri => Some(404),
            _ => None,
        };
    }
    conversion_of(e).and_then(|(conversion, _)| (conversion.http_status)(e))
}

/// A throwable as the PHP throwable it is, with its previous ones: a
/// `Thrown`, a registered
/// error type, or the class and message this crate gives it.
pub fn to_thrown(
    e: &(dyn std::error::Error + 'static),
) -> php2rs_compatibility_tools::value::Thrown {
    // `to_thrown(&throwable)` gives the shared pointer as the error, and
    // not what it holds.
    if let Some(e) = e.downcast_ref::<Throwable>() {
        return to_thrown(&**e);
    }
    if let Some(e) = e.downcast_ref::<php2rs_compatibility_tools::value::Thrown>() {
        return e.clone();
    }
    if let Some(e) = e.downcast_ref::<symfony_dependency_injection::exception::Error>() {
        return container_thrown(e);
    }
    if let Some(thrown) = converted(e) {
        return thrown;
    }
    let mut thrown = php2rs_compatibility_tools::value::Thrown::new(class_of(e), message_of(e), 0);
    if let Some(e) = e.downcast_ref::<HttpException>() {
        // PHP-style code can let it go on: the object keeps the status.
        thrown.code = e.code;
        thrown.object = Some(new_object(ThrowableObject(Arc::new(e.clone()))));
    }
    thrown.previous =
        crate::throwable_object::previous_of(e).map(|previous| Box::new(to_thrown(&*previous)));
    thrown
}

/// An error of the container (a service whose creation threw) as the
/// PHP throwable it is, with its previous ones.
fn container_thrown(
    e: &symfony_dependency_injection::exception::Error,
) -> php2rs_compatibility_tools::value::Thrown {
    let mut thrown =
        php2rs_compatibility_tools::value::Thrown::new(e.class(), e.message(), e.code());
    thrown.previous = e
        .previous()
        .map(|previous| Box::new(container_thrown(previous)));
    thrown
}

/// The classes a throwable is an instance of, its class first; an error
/// type this crate does not know is an `\Exception`.
pub fn ancestry(e: &(dyn std::error::Error + 'static)) -> Vec<&'static str> {
    if let Some(e) = e.downcast_ref::<HttpException>() {
        return e.class.ancestry();
    }
    if let Some(e) = e.downcast_ref::<PhpException>() {
        return e.class.ancestry().to_vec();
    }
    if let Some(e) = e.downcast_ref::<crate::user_exception::UserException>() {
        return e.class.ancestry();
    }
    if e.downcast_ref::<ControllerDoesNotReturnResponseException>()
        .is_some()
    {
        return vec![
            ControllerDoesNotReturnResponseException::CLASS,
            "LogicException",
            "Exception",
            "Throwable",
        ];
    }
    if e.downcast_ref::<CacheWasLockedException>().is_some() {
        return vec![CacheWasLockedException::CLASS, "Exception", "Throwable"];
    }
    if let Some(e) = e.downcast_ref::<symfony_http_foundation::exception::Error>() {
        return e.class().ancestry().to_vec();
    }
    if let Some(e) = e.downcast_ref::<symfony_routing::exception::Error>() {
        return e.class().ancestry().to_vec();
    }
    if let Some(e) = e.downcast_ref::<symfony_uid::Error>() {
        return e.class().ancestry().to_vec();
    }
    vec!["Exception", "Throwable"]
}

/// `$e instanceof $class`.
pub fn instance_of(e: &(dyn std::error::Error + 'static), class: &str) -> bool {
    if let Some(thrown) = e.downcast_ref::<php2rs_compatibility_tools::value::Thrown>() {
        return crate::thrown::is_a(thrown, class);
    }
    ancestry(e).contains(&class)
        || conversion_of(e).is_some_and(|(conversion, _)| (conversion.instance_of)(e, class))
}

/// `$e::class`.
pub fn class_of(e: &(dyn std::error::Error + 'static)) -> &'static str {
    ancestry(e).first().copied().unwrap_or("Exception")
}

/// `Symfony\Component\HttpKernel\Exception\HttpExceptionInterface`.
pub const HTTP_EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\Exception\\HttpExceptionInterface";

/// `Symfony\Component\HttpFoundation\Exception\RequestExceptionInterface`.
pub const REQUEST_EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\HttpFoundation\\Exception\\RequestExceptionInterface";

/// The PHP throwables an application or a test throws that are not
/// Symfony classes, and `HttpKernel`'s two plain exceptions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhpClass {
    Exception,
    RuntimeException,
    LogicException,
    InvalidArgumentException,
    UnexpectedValueException,
    BadMethodCallException,
    /// `\ReflectionException`.
    ReflectionException,
    Error,
    TypeError,
    /// `\ArgumentCountError`, a `\TypeError`.
    ArgumentCountError,
    ValueError,
    /// `\UnhandledMatchError`: a `match` without a matching arm.
    UnhandledMatchError,
    /// `Symfony\Component\HttpKernel\Exception\NearMissValueResolverException`:
    /// a value resolver that could almost resolve an argument, with the
    /// reason.
    NearMissValueResolverException,
    /// `Symfony\Component\HttpKernel\Exception\ResolverNotFoundException`.
    ResolverNotFoundException,
    /// `Symfony\Component\HttpKernel\Exception\UnexpectedSessionUsageException`.
    UnexpectedSessionUsageException,
    /// `Symfony\Component\HttpKernel\Exception\InvalidMetadataException`
    /// (upstream declares it and throws it nowhere).
    InvalidMetadataException,
}

impl PhpClass {
    /// All of them.
    pub(crate) const ALL: [Self; 16] = [
        Self::Exception,
        Self::RuntimeException,
        Self::LogicException,
        Self::InvalidArgumentException,
        Self::UnexpectedValueException,
        Self::BadMethodCallException,
        Self::ReflectionException,
        Self::Error,
        Self::TypeError,
        Self::ArgumentCountError,
        Self::ValueError,
        Self::UnhandledMatchError,
        Self::NearMissValueResolverException,
        Self::ResolverNotFoundException,
        Self::UnexpectedSessionUsageException,
        Self::InvalidMetadataException,
    ];

    /// The class and what it extends.
    pub const fn ancestry(self) -> &'static [&'static str] {
        match self {
            Self::Exception => &["Exception", "Throwable"],
            Self::RuntimeException => &["RuntimeException", "Exception", "Throwable"],
            Self::LogicException => &["LogicException", "Exception", "Throwable"],
            Self::InvalidArgumentException => &[
                "InvalidArgumentException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::UnexpectedValueException => &[
                "UnexpectedValueException",
                "RuntimeException",
                "Exception",
                "Throwable",
            ],
            Self::BadMethodCallException => &[
                "BadMethodCallException",
                "BadFunctionCallException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::ReflectionException => &["ReflectionException", "Exception", "Throwable"],
            Self::Error => &["Error", "Throwable"],
            Self::TypeError => &["TypeError", "Error", "Throwable"],
            Self::ArgumentCountError => &["ArgumentCountError", "TypeError", "Error", "Throwable"],
            Self::ValueError => &["ValueError", "Error", "Throwable"],
            Self::UnhandledMatchError => &["UnhandledMatchError", "Error", "Throwable"],
            Self::NearMissValueResolverException => &[
                "Symfony\\Component\\HttpKernel\\Exception\\NearMissValueResolverException",
                "RuntimeException",
                "Exception",
                "Throwable",
            ],
            Self::ResolverNotFoundException => &[
                "Symfony\\Component\\HttpKernel\\Exception\\ResolverNotFoundException",
                "RuntimeException",
                "Exception",
                "Throwable",
            ],
            Self::UnexpectedSessionUsageException => &[
                "Symfony\\Component\\HttpKernel\\Exception\\UnexpectedSessionUsageException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::InvalidMetadataException => &[
                "Symfony\\Component\\HttpKernel\\Exception\\InvalidMetadataException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
        }
    }
}

/// A PHP built-in throwable (`new \RuntimeException($message)`).
#[derive(Debug, Clone)]
pub struct PhpException {
    class: PhpClass,
    message: PhpString,
    code: i64,
    previous: Option<Throwable>,
    file: PhpString,
    line: i64,
}

impl PhpException {
    pub fn new(class: PhpClass, message: impl Into<PhpString>) -> Self {
        Self {
            class,
            message: message.into(),
            code: 0,
            previous: None,
            file: PhpString::default(),
            line: 0,
        }
    }

    /// Where it was thrown (`getFile()`, `getLine()`); a Rust error has
    /// no PHP location unless one is given (PLAN.md decision 23).
    #[must_use]
    pub fn with_location(mut self, file: impl Into<PhpString>, line: i64) -> Self {
        self.file = file.into();
        self.line = line;
        self
    }

    /// `getFile()`.
    pub fn get_file(&self) -> &PhpString {
        &self.file
    }

    /// `getLine()`.
    pub fn get_line(&self) -> i64 {
        self.line
    }

    /// With `$previous`.
    #[must_use]
    pub fn with_previous(mut self, previous: Throwable) -> Self {
        self.previous = Some(previous);
        self
    }

    /// With `$code`.
    #[must_use]
    pub fn with_code(mut self, code: i64) -> Self {
        self.code = code;
        self
    }

    /// As a shared throwable.
    pub fn throwable(self) -> Throwable {
        Arc::new(self)
    }

    pub fn class(&self) -> PhpClass {
        self.class
    }

    /// `getMessage()`.
    pub fn get_message(&self) -> &PhpString {
        &self.message
    }

    /// `getCode()`.
    pub fn get_code(&self) -> i64 {
        self.code
    }

    /// `getPrevious()`.
    pub fn get_previous(&self) -> Option<&Throwable> {
        self.previous.as_ref()
    }
}

impl fmt::Display for PhpException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message.to_string_lossy())
    }
}

impl std::error::Error for PhpException {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.previous
            .as_deref()
            .map(|e| e as &(dyn std::error::Error + 'static))
    }
}

/// `HttpException` and its subclasses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpClass {
    Http,
    AccessDenied,
    BadRequest,
    Conflict,
    Gone,
    LengthRequired,
    Locked,
    MethodNotAllowed,
    NotAcceptable,
    NotFound,
    PreconditionFailed,
    PreconditionRequired,
    ServiceUnavailable,
    TooManyRequests,
    Unauthorized,
    UnprocessableEntity,
    UnsupportedMediaType,
    /// A `ConflictHttpException`.
    ConcurrentRequest,
    PaymentRequired,
    RequestTimeout,
    ContentTooLarge,
    RangeNotSatisfiable,
    ExpectationFailed,
    FailedDependency,
    TooEarly,
    UnavailableForLegalReasons,
    NotImplemented,
    /// A direct subclass of `HttpException` that another component or the
    /// application declares: its name.
    Subclass(&'static str),
}

/// The classes of this component, which only need a name.
const HTTP_CLASSES: [HttpClass; 27] = [
    HttpClass::Http,
    HttpClass::AccessDenied,
    HttpClass::BadRequest,
    HttpClass::Conflict,
    HttpClass::Gone,
    HttpClass::LengthRequired,
    HttpClass::Locked,
    HttpClass::MethodNotAllowed,
    HttpClass::NotAcceptable,
    HttpClass::NotFound,
    HttpClass::PreconditionFailed,
    HttpClass::PreconditionRequired,
    HttpClass::ServiceUnavailable,
    HttpClass::TooManyRequests,
    HttpClass::Unauthorized,
    HttpClass::UnprocessableEntity,
    HttpClass::UnsupportedMediaType,
    HttpClass::ConcurrentRequest,
    HttpClass::PaymentRequired,
    HttpClass::RequestTimeout,
    HttpClass::ContentTooLarge,
    HttpClass::RangeNotSatisfiable,
    HttpClass::ExpectationFailed,
    HttpClass::FailedDependency,
    HttpClass::TooEarly,
    HttpClass::UnavailableForLegalReasons,
    HttpClass::NotImplemented,
];

const HTTP_EXCEPTION: &str = "Symfony\\Component\\HttpKernel\\Exception\\HttpException";

impl HttpClass {
    /// `$e::class`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Http => HTTP_EXCEPTION,
            Self::AccessDenied => {
                "Symfony\\Component\\HttpKernel\\Exception\\AccessDeniedHttpException"
            }
            Self::BadRequest => {
                "Symfony\\Component\\HttpKernel\\Exception\\BadRequestHttpException"
            }
            Self::Conflict => "Symfony\\Component\\HttpKernel\\Exception\\ConflictHttpException",
            Self::Gone => "Symfony\\Component\\HttpKernel\\Exception\\GoneHttpException",
            Self::LengthRequired => {
                "Symfony\\Component\\HttpKernel\\Exception\\LengthRequiredHttpException"
            }
            Self::Locked => "Symfony\\Component\\HttpKernel\\Exception\\LockedHttpException",
            Self::MethodNotAllowed => {
                "Symfony\\Component\\HttpKernel\\Exception\\MethodNotAllowedHttpException"
            }
            Self::NotAcceptable => {
                "Symfony\\Component\\HttpKernel\\Exception\\NotAcceptableHttpException"
            }
            Self::NotFound => "Symfony\\Component\\HttpKernel\\Exception\\NotFoundHttpException",
            Self::PreconditionFailed => {
                "Symfony\\Component\\HttpKernel\\Exception\\PreconditionFailedHttpException"
            }
            Self::PreconditionRequired => {
                "Symfony\\Component\\HttpKernel\\Exception\\PreconditionRequiredHttpException"
            }
            Self::ServiceUnavailable => {
                "Symfony\\Component\\HttpKernel\\Exception\\ServiceUnavailableHttpException"
            }
            Self::TooManyRequests => {
                "Symfony\\Component\\HttpKernel\\Exception\\TooManyRequestsHttpException"
            }
            Self::Unauthorized => {
                "Symfony\\Component\\HttpKernel\\Exception\\UnauthorizedHttpException"
            }
            Self::UnprocessableEntity => {
                "Symfony\\Component\\HttpKernel\\Exception\\UnprocessableEntityHttpException"
            }
            Self::UnsupportedMediaType => {
                "Symfony\\Component\\HttpKernel\\Exception\\UnsupportedMediaTypeHttpException"
            }
            Self::ConcurrentRequest => {
                "Symfony\\Component\\HttpKernel\\Exception\\ConcurrentRequestHttpException"
            }
            Self::PaymentRequired => {
                "Symfony\\Component\\HttpKernel\\Exception\\PaymentRequiredHttpException"
            }
            Self::RequestTimeout => {
                "Symfony\\Component\\HttpKernel\\Exception\\RequestTimeoutHttpException"
            }
            Self::ContentTooLarge => {
                "Symfony\\Component\\HttpKernel\\Exception\\ContentTooLargeHttpException"
            }
            Self::RangeNotSatisfiable => {
                "Symfony\\Component\\HttpKernel\\Exception\\RangeNotSatisfiableHttpException"
            }
            Self::ExpectationFailed => {
                "Symfony\\Component\\HttpKernel\\Exception\\ExpectationFailedHttpException"
            }
            Self::FailedDependency => {
                "Symfony\\Component\\HttpKernel\\Exception\\FailedDependencyHttpException"
            }
            Self::TooEarly => "Symfony\\Component\\HttpKernel\\Exception\\TooEarlyHttpException",
            Self::UnavailableForLegalReasons => {
                "Symfony\\Component\\HttpKernel\\Exception\\UnavailableForLegalReasonsHttpException"
            }
            Self::NotImplemented => {
                "Symfony\\Component\\HttpKernel\\Exception\\NotImplementedHttpException"
            }
            Self::Subclass(name) => name,
        }
    }

    /// The class of this component with the name.
    pub(crate) fn named(name: &str) -> Option<Self> {
        HTTP_CLASSES.into_iter().find(|class| class.name() == name)
    }

    /// The status code that the constructor of the class sets; `None` for
    /// a class whose status code is an argument.
    pub(crate) const fn status_code(self) -> Option<i64> {
        Some(match self {
            Self::Http | Self::Subclass(_) => return None,
            Self::Conflict | Self::ConcurrentRequest => 409,
            Self::AccessDenied => 403,
            Self::BadRequest => 400,
            Self::Gone => 410,
            Self::LengthRequired => 411,
            Self::Locked => 423,
            Self::MethodNotAllowed => 405,
            Self::NotAcceptable => 406,
            Self::NotFound => 404,
            Self::PreconditionFailed => 412,
            Self::PreconditionRequired => 428,
            Self::ServiceUnavailable => 503,
            Self::TooManyRequests => 429,
            Self::Unauthorized => 401,
            Self::UnprocessableEntity => 422,
            Self::UnsupportedMediaType => 415,
            Self::PaymentRequired => 402,
            Self::RequestTimeout => 408,
            Self::ContentTooLarge => 413,
            Self::RangeNotSatisfiable => 416,
            Self::ExpectationFailed => 417,
            Self::FailedDependency => 424,
            Self::TooEarly => 425,
            Self::UnavailableForLegalReasons => 451,
            Self::NotImplemented => 501,
        })
    }

    pub(crate) fn ancestry(self) -> Vec<&'static str> {
        let mut classes = Vec::with_capacity(7);
        if self != Self::Http {
            classes.push(self.name());
        }
        if self == Self::ConcurrentRequest {
            classes.push(Self::Conflict.name());
        }
        classes.extend([
            HTTP_EXCEPTION,
            HTTP_EXCEPTION_INTERFACE,
            "RuntimeException",
            "Exception",
            "Throwable",
        ]);
        classes
    }
}

/// The arguments the subclasses share after their own:
/// `$message = '', ?\Throwable $previous = null, int $code = 0, array
/// $headers = []`.
#[derive(Debug, Clone, Default)]
pub struct HttpArgs {
    pub message: PhpString,
    pub previous: Option<Throwable>,
    pub code: i64,
    pub headers: PhpArray,
}

impl HttpArgs {
    /// Only a message.
    pub fn message(message: impl Into<PhpString>) -> Self {
        Self {
            message: message.into(),
            ..Self::default()
        }
    }
}

/// `Symfony\Component\HttpKernel\Exception\HttpException` (an
/// `HttpExceptionInterface`, a `\RuntimeException`) or one of its
/// subclasses.
#[derive(Debug, Clone)]
pub struct HttpException {
    class: HttpClass,
    status_code: i64,
    message: PhpString,
    previous: Option<Throwable>,
    headers: PhpArray,
    code: i64,
    /// `$key` and `$factory` of a `ConcurrentRequestHttpException`.
    lock: Option<(PhpString, PhpString)>,
}

impl HttpException {
    /// `new HttpException($statusCode, $message, $previous, $headers,
    /// $code)`.
    pub fn new(status_code: i64, args: HttpArgs) -> Self {
        Self::of(HttpClass::Http, status_code, args)
    }

    fn of(class: HttpClass, status_code: i64, args: HttpArgs) -> Self {
        Self {
            class,
            status_code,
            message: args.message,
            previous: args.previous,
            headers: args.headers,
            code: args.code,
            lock: None,
        }
    }

    /// `new $class(...)`, for a class that another component or the
    /// application declares as a direct subclass of `HttpException`.
    pub fn subclass(class: &'static str, status_code: i64, args: HttpArgs) -> Self {
        Self::of(HttpClass::Subclass(class), status_code, args)
    }

    /// `HttpException::fromStatusCode($statusCode, ...)`: the subclass for
    /// the status, else an `HttpException`.
    pub fn from_status_code(status_code: i64, args: HttpArgs) -> Self {
        match status_code {
            400 => Self::bad_request(args),
            402 => Self::payment_required(args),
            403 => Self::access_denied(args),
            404 => Self::not_found(args),
            406 => Self::not_acceptable(args),
            408 => Self::request_timeout(args),
            409 => Self::conflict(args),
            410 => Self::gone(args),
            411 => Self::length_required(args),
            412 => Self::precondition_failed(args),
            413 => Self::content_too_large(args),
            415 => Self::unsupported_media_type(args),
            416 => Self::range_not_satisfiable(args),
            417 => Self::expectation_failed(args),
            422 => Self::unprocessable_entity(args),
            423 => Self::locked(args),
            424 => Self::failed_dependency(args),
            425 => Self::too_early(args),
            428 => Self::precondition_required(args),
            429 => Self::too_many_requests(Value::Null, args),
            451 => Self::unavailable_for_legal_reasons(args),
            501 => Self::not_implemented(args),
            503 => Self::service_unavailable(Value::Null, args),
            _ => Self::new(status_code, args),
        }
    }

    /// `new AccessDeniedHttpException(...)` (403).
    pub fn access_denied(args: HttpArgs) -> Self {
        Self::of(HttpClass::AccessDenied, 403, args)
    }

    /// `new BadRequestHttpException(...)` (400).
    pub fn bad_request(args: HttpArgs) -> Self {
        Self::of(HttpClass::BadRequest, 400, args)
    }

    /// `new ConflictHttpException(...)` (409).
    pub fn conflict(args: HttpArgs) -> Self {
        Self::of(HttpClass::Conflict, 409, args)
    }

    /// `new PaymentRequiredHttpException(...)` (402).
    pub fn payment_required(args: HttpArgs) -> Self {
        Self::of(HttpClass::PaymentRequired, 402, args)
    }

    /// `new RequestTimeoutHttpException(...)` (408).
    pub fn request_timeout(args: HttpArgs) -> Self {
        Self::of(HttpClass::RequestTimeout, 408, args)
    }

    /// `new ContentTooLargeHttpException(...)` (413).
    pub fn content_too_large(args: HttpArgs) -> Self {
        Self::of(HttpClass::ContentTooLarge, 413, args)
    }

    /// `new RangeNotSatisfiableHttpException(...)` (416).
    pub fn range_not_satisfiable(args: HttpArgs) -> Self {
        Self::of(HttpClass::RangeNotSatisfiable, 416, args)
    }

    /// `new ExpectationFailedHttpException(...)` (417).
    pub fn expectation_failed(args: HttpArgs) -> Self {
        Self::of(HttpClass::ExpectationFailed, 417, args)
    }

    /// `new FailedDependencyHttpException(...)` (424).
    pub fn failed_dependency(args: HttpArgs) -> Self {
        Self::of(HttpClass::FailedDependency, 424, args)
    }

    /// `new TooEarlyHttpException(...)` (425).
    pub fn too_early(args: HttpArgs) -> Self {
        Self::of(HttpClass::TooEarly, 425, args)
    }

    /// `new UnavailableForLegalReasonsHttpException(...)` (451).
    pub fn unavailable_for_legal_reasons(args: HttpArgs) -> Self {
        Self::of(HttpClass::UnavailableForLegalReasons, 451, args)
    }

    /// `new NotImplementedHttpException(...)` (501).
    pub fn not_implemented(args: HttpArgs) -> Self {
        Self::of(HttpClass::NotImplemented, 501, args)
    }

    /// `new ConcurrentRequestHttpException($key, $factory, $previous,
    /// $code, $headers)` (409): the key of the lock that the concurrent
    /// request holds, and the name of the lock factory. The message of
    /// `args` is not read.
    pub fn concurrent_request(
        key: impl Into<PhpString>,
        factory: impl Into<PhpString>,
        args: HttpArgs,
    ) -> Self {
        let args = HttpArgs {
            message: PhpString::from("A concurrent request is already being processed."),
            ..args
        };
        Self {
            lock: Some((key.into(), factory.into())),
            ..Self::of(HttpClass::ConcurrentRequest, 409, args)
        }
    }

    /// `$key` and `$factory` of a `ConcurrentRequestHttpException`.
    pub fn lock(&self) -> Option<(&PhpString, &PhpString)> {
        self.lock.as_ref().map(|(key, factory)| (key, factory))
    }

    /// `new GoneHttpException(...)` (410).
    pub fn gone(args: HttpArgs) -> Self {
        Self::of(HttpClass::Gone, 410, args)
    }

    /// `new LengthRequiredHttpException(...)` (411).
    pub fn length_required(args: HttpArgs) -> Self {
        Self::of(HttpClass::LengthRequired, 411, args)
    }

    /// `new LockedHttpException(...)` (423).
    pub fn locked(args: HttpArgs) -> Self {
        Self::of(HttpClass::Locked, 423, args)
    }

    /// `new MethodNotAllowedHttpException($allow, ...)` (405): `Allow` is
    /// the methods joined by `, ` and upper-cased.
    pub fn method_not_allowed<S: AsRef<[u8]>>(
        allow: impl IntoIterator<Item = S>,
        mut args: HttpArgs,
    ) -> Self {
        let joined: Vec<Vec<u8>> = allow.into_iter().map(|m| m.as_ref().to_vec()).collect();
        let allow = joined.join(&b", "[..]).to_ascii_uppercase();
        args.headers.insert(
            Key::from_bytes(b"Allow"),
            Value::String(PhpString::from(allow)),
        );
        Self::of(HttpClass::MethodNotAllowed, 405, args)
    }

    /// `new NotAcceptableHttpException(...)` (406).
    pub fn not_acceptable(args: HttpArgs) -> Self {
        Self::of(HttpClass::NotAcceptable, 406, args)
    }

    /// `new NotFoundHttpException(...)` (404).
    pub fn not_found(args: HttpArgs) -> Self {
        Self::of(HttpClass::NotFound, 404, args)
    }

    /// `new PreconditionFailedHttpException(...)` (412).
    pub fn precondition_failed(args: HttpArgs) -> Self {
        Self::of(HttpClass::PreconditionFailed, 412, args)
    }

    /// `new PreconditionRequiredHttpException(...)` (428).
    pub fn precondition_required(args: HttpArgs) -> Self {
        Self::of(HttpClass::PreconditionRequired, 428, args)
    }

    /// `new ServiceUnavailableHttpException($retryAfter, ...)` (503): a
    /// truthy `retry_after` (`int|string|null`) is the `Retry-After`
    /// header.
    pub fn service_unavailable(retry_after: Value, mut args: HttpArgs) -> Self {
        if retry_after.is_truthy() {
            args.headers
                .insert(Key::from_bytes(b"Retry-After"), retry_after);
        }
        Self::of(HttpClass::ServiceUnavailable, 503, args)
    }

    /// `new TooManyRequestsHttpException($retryAfter, ...)` (429): a
    /// truthy `retry_after` (`int|string|null`) is the `Retry-After`
    /// header.
    pub fn too_many_requests(retry_after: Value, mut args: HttpArgs) -> Self {
        if retry_after.is_truthy() {
            args.headers
                .insert(Key::from_bytes(b"Retry-After"), retry_after);
        }
        Self::of(HttpClass::TooManyRequests, 429, args)
    }

    /// `new UnauthorizedHttpException($challenge, ...)` (401): the
    /// challenge is the `WWW-Authenticate` header.
    pub fn unauthorized(challenge: impl Into<PhpString>, mut args: HttpArgs) -> Self {
        args.headers.insert(
            Key::from_bytes(b"WWW-Authenticate"),
            Value::String(challenge.into()),
        );
        Self::of(HttpClass::Unauthorized, 401, args)
    }

    /// `new UnprocessableEntityHttpException(...)` (422).
    pub fn unprocessable_entity(args: HttpArgs) -> Self {
        Self::of(HttpClass::UnprocessableEntity, 422, args)
    }

    /// `new UnsupportedMediaTypeHttpException(...)` (415).
    pub fn unsupported_media_type(args: HttpArgs) -> Self {
        Self::of(HttpClass::UnsupportedMediaType, 415, args)
    }

    /// As a shared throwable.
    pub fn throwable(self) -> Throwable {
        Arc::new(self)
    }

    pub fn class(&self) -> HttpClass {
        self.class
    }

    /// `$e instanceof $class`.
    pub fn is_a(&self, class: &str) -> bool {
        self.class.ancestry().contains(&class)
    }

    /// `getStatusCode()`.
    pub fn get_status_code(&self) -> i64 {
        self.status_code
    }

    /// `getHeaders()`.
    pub fn get_headers(&self) -> &PhpArray {
        &self.headers
    }

    /// `setHeaders($headers)`.
    pub fn set_headers(&mut self, headers: PhpArray) {
        self.headers = headers;
    }

    /// Sets `$previous`, as `ErrorListener` does by reflection.
    pub fn set_previous(&mut self, previous: Option<Throwable>) {
        self.previous = previous;
    }

    /// `getMessage()`.
    pub fn get_message(&self) -> &PhpString {
        &self.message
    }

    /// `getCode()`.
    pub fn get_code(&self) -> i64 {
        self.code
    }

    /// `getPrevious()`.
    pub fn get_previous(&self) -> Option<&Throwable> {
        self.previous.as_ref()
    }
}

impl fmt::Display for HttpException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message.to_string_lossy())
    }
}

impl std::error::Error for HttpException {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.previous
            .as_deref()
            .map(|e| e as &(dyn std::error::Error + 'static))
    }
}

/// `Symfony\Component\HttpKernel\Exception\ControllerDoesNotReturnResponseException`,
/// a `\LogicException`.
#[derive(Debug, Clone)]
pub struct ControllerDoesNotReturnResponseException {
    message: PhpString,
}

impl ControllerDoesNotReturnResponseException {
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\Exception\\ControllerDoesNotReturnResponseException";

    pub fn new(message: impl Into<PhpString>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// `getMessage()`.
    pub fn get_message(&self) -> &PhpString {
        &self.message
    }
}

impl fmt::Display for ControllerDoesNotReturnResponseException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message.to_string_lossy())
    }
}

impl std::error::Error for ControllerDoesNotReturnResponseException {}

/// `$e->getMessage()` for a throwable this crate knows, else its
/// `Display` text.
pub fn message_of(e: &(dyn std::error::Error + 'static)) -> PhpString {
    if let Some(e) = e.downcast_ref::<php2rs_compatibility_tools::value::Thrown>() {
        return e.message.clone();
    }
    if let Some(e) = e.downcast_ref::<HttpException>() {
        return e.message.clone();
    }
    if let Some(e) = e.downcast_ref::<PhpException>() {
        return e.message.clone();
    }
    if let Some(e) = e.downcast_ref::<crate::user_exception::UserException>() {
        return e.message.clone();
    }
    if let Some(e) = e.downcast_ref::<ControllerDoesNotReturnResponseException>() {
        return e.message.clone();
    }
    if let Some(e) = e.downcast_ref::<symfony_http_foundation::exception::Error>() {
        return e.message().clone();
    }
    if let Some(e) = e.downcast_ref::<symfony_routing::exception::Error>() {
        return e.message().clone();
    }
    if let Some(e) = e.downcast_ref::<symfony_uid::Error>() {
        return PhpString::from(e.message());
    }
    converted(e).map_or_else(|| PhpString::from(e.to_string()), |thrown| thrown.message)
}
