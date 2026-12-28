//! Port of Symfony\Component\Security\Http\RememberMe\AbstractRememberMeHandler.php:
//! what the remember-me handlers share (options, the user provider, the
//! cookie in the main request's attributes).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http RememberMe/AbstractRememberMeHandler.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use psr_log::{ContextValue, LoggerInterface};
use symfony_http_foundation::cookie::{Cookie, Options};
use symfony_http_foundation::cookie_object::CookieObject;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_security_core::Error;
use symfony_security_core::user::UserRef;
use symfony_security_core::user::user_provider_interface::UserProviderInterface;

use super::RememberMeDetails;
use super::response_listener::{COOKIE_ATTR_NAME, COOKIES_ATTR_NAME};

/// The handlers' `$options`, with upstream's defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "upstream's option keys")]
pub struct RememberMeOptions {
    /// `name` (`REMEMBERME`).
    pub name: String,
    /// `lifetime` in seconds (one year).
    pub lifetime: i64,
    /// `path` (`/`).
    pub path: String,
    /// `domain`.
    pub domain: Option<String>,
    /// `secure` (`false`; `None` = the request's `isSecure()`).
    pub secure: Option<bool>,
    /// `httponly` (`true`).
    pub httponly: bool,
    /// `samesite`.
    pub samesite: Option<String>,
    /// `always_remember_me` (`false`).
    pub always_remember_me: bool,
    /// `remember_me_parameter` (`_remember_me`).
    pub remember_me_parameter: String,
}

impl Default for RememberMeOptions {
    fn default() -> Self {
        Self {
            name: "REMEMBERME".to_owned(),
            lifetime: 31_536_000,
            path: "/".to_owned(),
            domain: None,
            secure: Some(false),
            httponly: true,
            samesite: None,
            always_remember_me: false,
            remember_me_parameter: "_remember_me".to_owned(),
        }
    }
}

/// `abstract class AbstractRememberMeHandler`: the shared part, which the
/// handlers hold.
pub struct AbstractRememberMeHandler {
    user_provider: Arc<dyn UserProviderInterface>,
    request_stack: RequestStack,
    options: RememberMeOptions,
    logger: Option<Arc<dyn LoggerInterface>>,
}

fn http(e: &symfony_http_foundation::exception::Error) -> Error {
    Error::php("InvalidArgumentException", e.to_string())
}

impl AbstractRememberMeHandler {
    /// `parent::__construct($userProvider, $requestStack, $options,
    /// $logger)`.
    pub fn new(
        user_provider: Arc<dyn UserProviderInterface>,
        request_stack: RequestStack,
        options: RememberMeOptions,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            user_provider,
            request_stack,
            options,
            logger,
        }
    }

    /// `$this->options`.
    pub fn options(&self) -> &RememberMeOptions {
        &self.options
    }

    /// `$this->requestStack`.
    pub fn request_stack(&self) -> &RequestStack {
        &self.request_stack
    }

    /// `consumeRememberMeCookie($rememberMeDetails)`: loads the user and
    /// lets the handler's `processRememberMe()` check the cookie.
    ///
    /// # Errors
    ///
    /// What the user provider or `process_remember_me` throws.
    pub fn consume_remember_me_cookie(
        &self,
        remember_me_details: &RememberMeDetails,
        process_remember_me: impl FnOnce(&RememberMeDetails, &UserRef) -> Result<(), Error>,
    ) -> Result<UserRef, Error> {
        let user = self
            .user_provider
            .load_user_by_identifier(remember_me_details.get_user_identifier())?;
        process_remember_me(remember_me_details, &user)?;

        if let Some(logger) = &self.logger {
            logger.info("Remember-me cookie accepted.", Vec::new());
        }

        Ok(user)
    }

    /// `clearRememberMeCookie()`.
    ///
    /// # Errors
    ///
    /// As [`Self::create_cookie`].
    pub fn clear_remember_me_cookie(&self) -> Result<(), Error> {
        if let Some(logger) = &self.logger {
            logger.debug(
                "Clearing remember-me cookie.",
                vec![(
                    "name".to_owned(),
                    ContextValue::String(self.options.name.clone()),
                )],
            );
        }

        self.create_cookie(None)
    }

    /// `createCookie($rememberMeDetails)`: the cookie (a clearing one for
    /// `None`) in the main request's attributes, for the `ResponseListener`.
    ///
    /// # Errors
    ///
    /// `LogicException` without a main request.
    pub fn create_cookie(
        &self,
        remember_me_details: Option<&RememberMeDetails>,
    ) -> Result<(), Error> {
        let Some(request) = self.request_stack.get_main_request() else {
            return Err(Error::php(
                "LogicException",
                "Cannot create the remember-me cookie; no master request available.",
            ));
        };

        let secure = match self.options.secure {
            Some(secure) => secure,
            None => request.with_mut(Request::is_secure).map_err(|e| http(&e))?,
        };

        let cookie = Cookie::new(
            self.options.name.as_str(),
            Options {
                value: remember_me_details.map(|d| PhpString::from(d.to_string())),
                expire: remember_me_details
                    .map_or(1, RememberMeDetails::get_expires)
                    .into(),
                path: Some(PhpString::from(self.options.path.as_str())),
                domain: self.options.domain.as_deref().map(PhpString::from),
                secure: Some(secure),
                http_only: self.options.httponly,
                raw: false,
                same_site: self.options.samesite.as_deref().map(PhpString::from),
                partitioned: false,
            },
        )
        .map_err(|e| http(&e))?;
        let cookie = CookieObject::value(cookie);

        // the ResponseListener configures the cookies saved in these
        // attributes on the final response object
        request.with_mut(|r| {
            let attributes = r.attributes_mut();
            attributes.set(COOKIE_ATTR_NAME, cookie.clone());
            let mut cookies = match attributes.get(COOKIES_ATTR_NAME, Value::Null) {
                Value::Array(cookies) => cookies,
                _ => PhpArray::new(),
            };
            let _ = cookies.push(cookie);
            attributes.set(COOKIES_ATTR_NAME, Value::Array(cookies));
        });

        Ok(())
    }
}
