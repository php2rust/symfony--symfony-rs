//! Port of Symfony\Component\Security\Csrf\SameOriginCsrfListener.php: on
//! the main response, clears the double-submit cookies of the request and
//! keeps the validation strategy in the session.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-csrf SameOriginCsrfListener.php

use std::sync::atomic::Ordering;

use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_http_foundation::header_bag::ClearCookie;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::session::Session;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::ResponseEvent;

use crate::exception::Error;

/// The default cookie name, `'csrf-token'`.
pub const DEFAULT_COOKIE_NAME: &str = "csrf-token";

/// `SameOriginCsrfListener`.
#[derive(Debug, Clone)]
pub struct SameOriginCsrfListener {
    cookie_name: String,
}

impl SameOriginCsrfListener {
    /// `new SameOriginCsrfListener($cookieName)`.
    ///
    /// # Errors
    ///
    /// PHP's `\InvalidArgumentException` for an empty cookie name or one
    /// with other characters than `-a-zA-Z0-9_`.
    pub fn new(cookie_name: &str) -> Result<Self, Error> {
        check_cookie_name(cookie_name)?;
        Ok(Self {
            cookie_name: cookie_name.to_owned(),
        })
    }

    /// `onKernelResponse($event)`.
    ///
    /// # Errors
    ///
    /// What the request or the session throws.
    pub fn on_kernel_response(&self, event: &ResponseEvent) -> Result<(), Error> {
        if !event.is_main_request() {
            return Ok(());
        }

        clear_cookies(&self.cookie_name, event.get_request(), event.get_response())?;
        persist_strategy(&self.cookie_name, event.get_request())
    }
}

/// The checks of the constructor: not empty, and
/// `preg_match('/^[-a-zA-Z0-9_]+$/D', $cookieName)`.
pub(crate) fn check_cookie_name(cookie_name: &str) -> Result<(), Error> {
    if cookie_name.is_empty() {
        return Err(Error::PhpInvalidArgument(
            "The cookie name cannot be empty.".to_owned(),
        ));
    }
    if !cookie_name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(Error::PhpInvalidArgument(
            "The cookie name contains invalid characters.".to_owned(),
        ));
    }
    Ok(())
}

/// The name of the double-submit cookies: `__Host-` first on a secure
/// request.
pub(crate) fn prefixed_cookie_name(cookie_name: &str, secure: bool) -> String {
    format!("{}{cookie_name}", if secure { "__Host-" } else { "" })
}

/// `clearCookies($request, $response)`: clears each cookie of the request
/// named `<cookie name>_...` whose value is the cookie name.
pub(crate) fn clear_cookies(
    cookie_name: &str,
    request: &RequestHandle,
    response: &ResponseHandle,
) -> Result<(), Error> {
    let found = request.with_mut(|r| -> Result<Option<(bool, Vec<String>)>, Error> {
        if !r.attributes().has(cookie_name) {
            return Ok(None);
        }
        let secure = r.is_secure()?;
        let prefix = format!("{}_", prefixed_cookie_name(cookie_name, secure));
        let names = r
            .cookies()
            .all()
            .iter()
            .filter(|(name, value)| {
                matches!(value, Value::String(v) if v.as_bytes() == cookie_name.as_bytes())
                    && name.bytes().starts_with(prefix.as_bytes())
            })
            .map(|(name, _)| String::from_utf8_lossy(&name.bytes()).into_owned())
            .collect();
        Ok(Some((secure, names)))
    })?;
    let Some((secure, names)) = found else {
        return Ok(());
    };

    response.with_mut(|r| -> Result<(), Error> {
        for name in &names {
            r.headers_mut().clear_cookie(
                name,
                Some("/"),
                None,
                ClearCookie {
                    secure,
                    http_only: false,
                    same_site: Some(PhpString::from("strict")),
                    partitioned: false,
                },
            )?;
        }
        Ok(())
    })
}

/// `persistStrategy($request)`: the strategy of the request's attribute
/// in the started session, without counting a use of the session.
pub(crate) fn persist_strategy(cookie_name: &str, request: &RequestHandle) -> Result<(), Error> {
    let found = request.with_mut(|r| -> Result<Option<_>, Error> {
        if !r.attributes().has(cookie_name) || !r.has_session(true) {
            return Ok(None);
        }
        let session = r.get_session()?;
        if !session.is_started() {
            return Ok(None);
        }
        Ok(Some((
            session,
            r.attributes().get(cookie_name, Value::Null),
        )))
    })?;
    let Some((session, strategy)) = found else {
        return Ok(());
    };

    without_usage(session.as_ref(), || session.set(cookie_name, strategy))?;
    Ok(())
}

/// Runs `f` with the session's usage index at `PHP_INT_MIN`, then puts
/// the index back (`$usageIndexReference = &$session->getUsageIndex()`),
/// so that what `f` does is not a use of the session. Other sessions than
/// `Session` have no index.
pub(crate) fn without_usage<T>(session: &dyn SessionInterface, f: impl FnOnce() -> T) -> T {
    let Some(index) = session.as_session().map(Session::get_usage_index) else {
        return f();
    };
    let value = index.swap(i64::MIN, Ordering::Relaxed);
    let result = f();
    index.store(value, Ordering::Relaxed);
    result
}
