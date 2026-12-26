//! Port of Symfony\Component\Security\Http\Authentication\AuthenticationUtils.php:
//! the last authentication error and username, for login forms.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authentication/AuthenticationUtils.php

use std::sync::Arc;

use php_value::Value;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_security_core::Error;

use crate::security_request_attributes::SecurityRequestAttributes;

/// `class AuthenticationUtils`.
pub struct AuthenticationUtils {
    request_stack: RequestStack,
}

fn session_error(e: &symfony_http_foundation::exception::Error) -> Error {
    Error::php("RuntimeException", e.to_string())
}

/// Where a login form value is kept.
enum Source {
    /// In the request's attributes: the value.
    Attribute(Value),
    /// In the session, when the request has one.
    Session(Arc<dyn SessionInterface>),
    None,
}

/// Where to look for `key`. The caller uses the session after the request
/// is released, because the first use makes the session listener read the
/// request.
fn attribute_or_session(request: &RequestHandle, key: &str) -> Result<Source, Error> {
    request.with_mut(|r| {
        if r.attributes().has(key) {
            Ok(Source::Attribute(r.attributes().get(key, Value::Null)))
        } else if r.has_session(false) {
            r.get_session()
                .map(Source::Session)
                .map_err(|e| session_error(&e))
        } else {
            Ok(Source::None)
        }
    })
}

impl AuthenticationUtils {
    /// `new AuthenticationUtils($requestStack)`.
    pub fn new(request_stack: RequestStack) -> Self {
        Self { request_stack }
    }

    /// `getLastAuthenticationError($clearSession)`: the exception object
    /// of the request's attributes, or else of the session (removed from it
    /// when `clear_session`).
    ///
    /// # Errors
    ///
    /// `LogicException` without a current request, and what the session
    /// throws.
    pub fn get_last_authentication_error(
        &self,
        clear_session: bool,
    ) -> Result<Option<Value>, Error> {
        let request = self.get_request()?;
        let key = SecurityRequestAttributes::AUTHENTICATION_ERROR;

        let authentication_exception = match attribute_or_session(&request, key)? {
            Source::Attribute(value) => value,
            Source::Session(session) => {
                if !session.has(key).map_err(|e| session_error(&e))? {
                    return Ok(None);
                }
                let authentication_exception = session
                    .get(key, Value::Null)
                    .map_err(|e| session_error(&e))?;

                if clear_session {
                    session.remove(key).map_err(|e| session_error(&e))?;
                }

                authentication_exception
            }
            Source::None => return Ok(None),
        };

        Ok(Some(authentication_exception).filter(|e| !e.is_null()))
    }

    /// `getLastUsername()`.
    ///
    /// # Errors
    ///
    /// `LogicException` without a current request, and what the session
    /// throws.
    pub fn get_last_username(&self) -> Result<Value, Error> {
        let request = self.get_request()?;
        let key = SecurityRequestAttributes::LAST_USERNAME;

        let value = match attribute_or_session(&request, key)? {
            Source::Attribute(value) => value,
            Source::Session(session) => session
                .get(key, Value::Null)
                .map_err(|e| session_error(&e))?,
            Source::None => Value::Null,
        };

        Ok(if value.is_null() {
            Value::from("")
        } else {
            value
        })
    }

    fn get_request(&self) -> Result<RequestHandle, Error> {
        self.request_stack.get_current_request().ok_or_else(|| {
            Error::php(
                "LogicException",
                "Request should exist so it can be processed for error.",
            )
        })
    }
}
