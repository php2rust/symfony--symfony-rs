//! `Symfony\Component\HttpFoundation\Test\Constraint`, and [`Constraint`]:
//! what these classes use of PHPUnit's `Constraint` (`evaluate()`, which
//! fails with "Failed asserting that ...", and the additional failure
//! description on the next line).
//!
//! Upstream: none

pub mod request_attribute_value_same;
pub mod response_cookie_value_same;
pub mod response_format_same;
pub mod response_has_cookie;
pub mod response_has_header;
pub mod response_header_location_same;
pub mod response_header_same;
pub mod response_is_redirected;
pub mod response_is_successful;
pub mod response_is_unprocessable;
pub mod response_status_code_same;
pub mod session_has_flash_message;

use std::fmt;
use std::fmt::Write as _;

use php2rs_compatibility_tools::value::PhpString;
pub use request_attribute_value_same::RequestAttributeValueSame;
pub use response_cookie_value_same::ResponseCookieValueSame;
pub use response_format_same::ResponseFormatSame;
pub use response_has_cookie::ResponseHasCookie;
pub use response_has_header::ResponseHasHeader;
pub use response_header_location_same::ResponseHeaderLocationSame;
pub use response_header_same::ResponseHeaderSame;
pub use response_is_redirected::ResponseIsRedirected;
pub use response_is_successful::ResponseIsSuccessful;
pub use response_is_unprocessable::ResponseIsUnprocessable;
pub use response_status_code_same::ResponseStatusCodeSame;
pub use session_has_flash_message::SessionHasFlashMessage;

use crate::cookie::Cookie;
use crate::header_bag::{Cookies, ResponseHeaderBag};
use crate::response::Response;

/// What `evaluate()` throws.
#[derive(Debug)]
pub enum Error {
    /// PHPUnit's `ExpectationFailedException`, with its message.
    ExpectationFailed(String),
    /// An exception `matches()` let through.
    Thrown(crate::exception::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ExpectationFailed(message) => f.write_str(message),
            Self::Thrown(error) => fmt::Display::fmt(error, f),
        }
    }
}

impl std::error::Error for Error {}

impl From<crate::exception::Error> for Error {
    fn from(error: crate::exception::Error) -> Self {
        Self::Thrown(error)
    }
}

/// A PHPUnit constraint on a `T` (a request or a response).
pub trait Constraint<T: ?Sized> {
    /// `toString()`.
    fn to_string(&self) -> String;

    /// `matches($other)`.
    ///
    /// # Errors
    ///
    /// What the request or response methods it calls throw.
    fn matches(&self, other: &T) -> crate::exception::Result<bool>;

    /// `failureDescription($other)`.
    fn failure_description(&self, other: &T) -> String;

    /// `additionalFailureDescription($other)`: PHPUnit's is `''`.
    fn additional_failure_description(&self, _other: &T) -> String {
        String::new()
    }

    /// `evaluate($other, $description, $returnResult)`: with
    /// `return_result`, whether it matches; else `Ok(true)` or
    /// [`Error::ExpectationFailed`].
    ///
    /// # Errors
    ///
    /// `other` does not match (without `return_result`), or `matches()`
    /// threw.
    fn evaluate(&self, other: &T, description: &str, return_result: bool) -> Result<bool, Error> {
        let success = self.matches(other)?;
        if return_result || success {
            return Ok(success);
        }
        let mut message = format!("Failed asserting that {}.", self.failure_description(other));
        let additional = self.additional_failure_description(other);
        if !additional.is_empty() {
            message.push('\n');
            message.push_str(&additional);
        }
        if !description.is_empty() {
            message = format!("{description}\n{message}");
        }
        Err(Error::ExpectationFailed(message))
    }
}

/// `has cookie "name" [with path "path"] [for domain "domain"]`.
fn cookie_description(name: &str, path: &str, domain: Option<&str>) -> String {
    let mut str = format!("has cookie \"{name}\"");
    if "/" != path {
        let _ = write!(str, " with path \"{path}\"");
    }
    if let Some(domain) = domain.filter(|d| !d.is_empty() && *d != "0") {
        let _ = write!(str, " for domain \"{domain}\"");
    }
    str
}

/// `getCookie($response)`: the first cookie of that name, path and
/// domain.
fn find_cookie<'a>(
    cookies: &'a [Cookie],
    name: &str,
    path: &str,
    domain: Option<&str>,
) -> Option<&'a Cookie> {
    cookies.iter().find(|cookie| {
        cookie.name().as_bytes() == name.as_bytes()
            && cookie.path().as_bytes() == path.as_bytes()
            && cookie.domain().map(PhpString::as_bytes) == domain.map(str::as_bytes)
    })
}

/// `$response->headers->getCookies()`.
fn flat_cookies(response: &Response) -> Vec<Cookie> {
    match response
        .headers()
        .get_cookies(ResponseHeaderBag::COOKIES_FLAT)
    {
        Ok(Cookies::Flat(cookies)) => cookies,
        _ => Vec::new(),
    }
}

/// `$verbose ? (string) $response : explode("\r\n\r\n", (string)
/// $response)[0]`.
fn response_text(response: &Response, verbose: bool) -> String {
    let text = response.to_php_string().to_string_lossy().into_owned();
    if verbose {
        return text;
    }
    text.split("\r\n\r\n").next().unwrap_or_default().to_owned()
}
