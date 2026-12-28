//! Port of Symfony\Component\Security\Http\Authenticator\AbstractLoginFormAuthenticator.php:
//! what a login form authenticator does by default, given its login URL:
//! it supports a POST to that URL, and redirects to the form on failure
//! and to start authentication.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/AbstractLoginFormAuthenticator.php Authenticator/InteractiveAuthenticatorInterface.php
//!
//! PHP's abstract class is a set of functions here: a subclass calls
//! them with its `getLoginUrl()`.

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpString};
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;

use super::debug::UnsupportedReasons;
use crate::exception_object::ExceptionObject;
use crate::security_request_attributes::SecurityRequestAttributes;

fn boxed(e: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(e)
}

/// `supports($request)`: a POST to the login URL.
///
/// # Errors
///
/// What reading the request throws.
pub fn supports(request: &mut Request, login_url: &[u8]) -> Result<bool, Throwable> {
    if !request.is_method("POST").map_err(boxed)? {
        let method = request.get_method().map_err(boxed)?;
        UnsupportedReasons::add_to(request, || {
            format!(
                "the request method is \"{}\", and only POST is supported",
                method.to_string_lossy()
            )
        });
        return Ok(false);
    }
    let mut url = request.get_base_url().map_err(boxed)?.as_bytes().to_vec();
    url.extend_from_slice(request.get_path_info().map_err(boxed)?.as_bytes());
    if login_url != url.as_slice() {
        UnsupportedReasons::add_to(request, || {
            format!(
                "the request path \"{}\" does not match the login URL \"{}\"",
                String::from_utf8_lossy(&url),
                String::from_utf8_lossy(login_url)
            )
        });
        return Ok(false);
    }
    Ok(true)
}

/// `onAuthenticationFailure($request, $exception)`: the exception goes
/// in the session, the user back to the login form.
///
/// # Errors
///
/// What the session or the redirect throws.
pub fn on_authentication_failure(
    request: &RequestHandle,
    exception: &Error,
    login_url: PhpString,
) -> Result<ResponseHandle, Throwable> {
    // The session is used after the request is released: the first use
    // makes the session listener read the request.
    let session = request.with_mut(|r| {
        r.has_session(false)
            .then(|| r.get_session().map_err(boxed))
            .transpose()
    })?;
    if let Some(session) = session {
        session
            .set(
                SecurityRequestAttributes::AUTHENTICATION_ERROR,
                ExceptionObject::value(exception.clone()),
            )
            .map_err(boxed)?;
    }
    start(login_url).map(Handle::new)
}

/// `start($request, $authException)`: a redirect to the login form.
///
/// # Errors
///
/// What making the redirect throws.
pub fn start(login_url: PhpString) -> Result<Response, Throwable> {
    let response =
        RedirectResponse::new(login_url, 302, Vec::<(&str, &str)>::new()).map_err(boxed)?;
    Ok(Response::from(response))
}

/// `isInteractive()`.
pub const fn is_interactive() -> bool {
    true
}
