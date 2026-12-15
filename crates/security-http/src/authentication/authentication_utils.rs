//! Port of Symfony\Component\Security\Http\Authentication\AuthenticationUtils.php:
//! the last authentication error and username, for login forms.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authentication/AuthenticationUtils.php

use php_value::Value;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_security_core::Error;

use crate::security_request_attributes::SecurityRequestAttributes;

/// `class AuthenticationUtils`.
pub struct AuthenticationUtils {
    request_stack: RequestStack,
}

fn session_error(e: &symfony_http_foundation::exception::Error) -> Error {
    Error::php("RuntimeException", e.to_string())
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

        request
            .with_mut(|r| {
                if r.attributes().has(key) {
                    return Ok(Some(r.attributes().get(key, Value::Null)));
                }
                if r.has_session(false) {
                    let session = r.get_session().map_err(|e| session_error(&e))?;
                    if session.has(key).map_err(|e| session_error(&e))? {
                        let authentication_exception = session
                            .get(key, Value::Null)
                            .map_err(|e| session_error(&e))?;

                        if clear_session {
                            session.remove(key).map_err(|e| session_error(&e))?;
                        }

                        return Ok(Some(authentication_exception));
                    }
                }

                Ok(None)
            })
            .map(|error| error.filter(|e| !e.is_null()))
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

        request.with_mut(|r: &mut Request| {
            let value = if r.attributes().has(key) {
                r.attributes().get(key, Value::Null)
            } else if r.has_session(false) {
                r.get_session()
                    .and_then(|session| session.get(key, Value::Null))
                    .map_err(|e| session_error(&e))?
            } else {
                Value::Null
            };

            Ok(if value.is_null() {
                Value::from("")
            } else {
                value
            })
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
