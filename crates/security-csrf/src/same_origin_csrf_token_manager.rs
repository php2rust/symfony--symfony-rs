//! Port of Symfony\Component\Security\Csrf\SameOriginCsrfTokenManager.php:
//! a stateless manager that validates tokens by the origin of the request
//! (`Sec-Fetch-Site`, `Origin`, `Referer`) or by a double-submitted token
//! (a cookie and/or a header), and keeps in the session which strategy
//! worked so that it cannot be downgraded.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-csrf SameOriginCsrfTokenManager.php

use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Value, ops};
use psr_log::LoggerInterface;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::ResponseEvent;

use crate::csrf_token::CsrfToken;
use crate::csrf_token_manager_interface::{CsrfTokenManagerInterface, CsrfTokenManagerRef};
use crate::exception::Error;
use crate::same_origin_csrf_listener::{
    self, DEFAULT_COOKIE_NAME, check_cookie_name, prefixed_cookie_name, without_usage,
};

/// The PHP class.
pub const CLASS: &str = "Symfony\\Component\\Security\\Csrf\\SameOriginCsrfTokenManager";

/// `TOKEN_MIN_LENGTH`.
pub const TOKEN_MIN_LENGTH: usize = 24;

/// `CHECK_*`: where the double-submitted token is checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CheckHeader {
    /// `CHECK_NO_HEADER` (0): in a cookie only.
    #[default]
    NoHeader,
    /// `CHECK_HEADER` (1): a header, when sent, must hold the token too.
    Header,
    /// `CHECK_ONLY_HEADER` (2): in a header only.
    OnlyHeader,
}

impl CheckHeader {
    /// The constant's value.
    pub const fn value(self) -> i64 {
        match self {
            Self::NoHeader => 0,
            Self::Header => 1,
            Self::OnlyHeader => 2,
        }
    }

    /// The constant of a value.
    pub const fn from_value(value: i64) -> Option<Self> {
        match value {
            0 => Some(Self::NoHeader),
            1 => Some(Self::Header),
            2 => Some(Self::OnlyHeader),
            _ => None,
        }
    }
}

/// `SameOriginCsrfTokenManager`.
pub struct SameOriginCsrfTokenManager {
    request_stack: RequestStack,
    logger: Option<Arc<dyn LoggerInterface>>,
    fallback_csrf_token_manager: Option<CsrfTokenManagerRef>,
    token_ids: HashSet<String>,
    check_header: CheckHeader,
    cookie_name: String,
}

impl fmt::Debug for SameOriginCsrfTokenManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SameOriginCsrfTokenManager")
            .field(
                "fallback_csrf_token_manager",
                &self.fallback_csrf_token_manager,
            )
            .field("token_ids", &self.token_ids)
            .field("check_header", &self.check_header)
            .field("cookie_name", &self.cookie_name)
            .finish_non_exhaustive()
    }
}

impl SameOriginCsrfTokenManager {
    /// `new SameOriginCsrfTokenManager($requestStack, $logger,
    /// $fallbackCsrfTokenManager, $tokenIds, $checkHeader, $cookieName)`;
    /// the cookie name defaults to `csrf-token`.
    ///
    /// # Errors
    ///
    /// PHP's `\InvalidArgumentException` for an empty cookie name or one
    /// with other characters than `-a-zA-Z0-9_`.
    pub fn new(
        request_stack: RequestStack,
        logger: Option<Arc<dyn LoggerInterface>>,
        fallback_csrf_token_manager: Option<CsrfTokenManagerRef>,
        token_ids: &[&str],
        check_header: CheckHeader,
        cookie_name: Option<&str>,
    ) -> Result<Self, Error> {
        let cookie_name = cookie_name.unwrap_or(DEFAULT_COOKIE_NAME);
        check_cookie_name(cookie_name)?;

        Ok(Self {
            request_stack,
            logger,
            fallback_csrf_token_manager,
            token_ids: token_ids.iter().map(|id| (*id).to_owned()).collect(),
            check_header,
            cookie_name: cookie_name.to_owned(),
        })
    }

    /// The fallback manager, for a token id this manager does not manage.
    fn fallback(&self, token_id: &str) -> Option<&CsrfTokenManagerRef> {
        if self.token_ids.contains(token_id) {
            return None;
        }
        self.fallback_csrf_token_manager.as_ref()
    }

    fn error(&self, message: &str) {
        if let Some(logger) = &self.logger {
            logger.error(message, Vec::new());
        }
    }

    fn warning(&self, message: &str) {
        if let Some(logger) = &self.logger {
            logger.warning(message, Vec::new());
        }
    }

    fn debug(&self, message: &str) {
        if let Some(logger) = &self.logger {
            logger.debug(message, Vec::new());
        }
    }

    /// `clearCookies($request, $response)`, deprecated since 8.1.
    ///
    /// # Errors
    ///
    /// What the request or the response throws.
    pub fn clear_cookies(
        &self,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<(), Error> {
        deprecated("clearCookies");

        same_origin_csrf_listener::clear_cookies(&self.cookie_name, request, response)
    }

    /// `persistStrategy($request)`, deprecated since 8.1.
    ///
    /// # Errors
    ///
    /// What the request or the session throws.
    pub fn persist_strategy(&self, request: &RequestHandle) -> Result<(), Error> {
        deprecated("persistStrategy");

        same_origin_csrf_listener::persist_strategy(&self.cookie_name, request)
    }

    /// `onKernelResponse($event)`, deprecated since 8.1.
    ///
    /// # Errors
    ///
    /// What the request, the response or the session throws.
    pub fn on_kernel_response(&self, event: &ResponseEvent) -> Result<(), Error> {
        deprecated("onKernelResponse");

        if !event.is_main_request() {
            return Ok(());
        }

        same_origin_csrf_listener::clear_cookies(
            &self.cookie_name,
            event.get_request(),
            event.get_response(),
        )?;
        same_origin_csrf_listener::persist_strategy(&self.cookie_name, event.get_request())
    }

    /// `isValidOrigin($request)`: whether the origin is valid, `None` if
    /// missing.
    fn is_valid_origin(request: &mut Request) -> Result<Option<bool>, Error> {
        if let Some(header) = request.headers().get("Sec-Fetch-Site", None) {
            return Ok(Some(header.as_bytes() == b"same-origin"));
        }

        let mut target = request.get_scheme_and_http_host()?.as_bytes().to_vec();
        target.push(b'/');
        let mut source = b"null".to_vec();

        for header in ["Origin", "Referer"] {
            if !request.headers().has(header) {
                continue;
            }
            source = request
                .headers()
                .get(header, None)
                .map_or_else(Vec::new, |value| value.as_bytes().to_vec());

            let mut with_slash = source.clone();
            with_slash.push(b'/');
            if with_slash.starts_with(&target) {
                return Ok(Some(true));
            }
        }

        Ok(if source == b"null" { None } else { Some(false) })
    }

    /// `isValidDoubleSubmit($request, $token)`: whether the double-submit
    /// is valid, `None` if missing.
    fn is_valid_double_submit(
        &self,
        request: &mut Request,
        token: &str,
    ) -> Result<Option<bool>, Error> {
        if self.cookie_name == token {
            return Ok(None);
        }

        if self.check_header != CheckHeader::NoHeader
            && request
                .headers()
                .get(&self.cookie_name, Some(token))
                .is_none_or(|value| value.as_bytes() != token.as_bytes())
        {
            self.warning("CSRF validation failed: wrong token found in header info.");

            return Ok(Some(false));
        }

        let cookie_name = format!(
            "{}_{token}",
            prefixed_cookie_name(&self.cookie_name, request.is_secure()?)
        );

        if self.check_header == CheckHeader::OnlyHeader {
            if !request.headers().has(&self.cookie_name) {
                return Ok(None);
            }

            // Ensure clearCookie() can remove any cookie filtered by a reverse-proxy
            request
                .cookies_mut()
                .set(&cookie_name, Value::from(self.cookie_name.as_str()))?;

            return Ok(Some(true));
        }

        let cookie_matches = matches!(
            request.cookies().all().get(&cookie_name.as_str().into()),
            Some(Value::String(value)) if value.as_bytes() == self.cookie_name.as_bytes()
        );
        let header_sent =
            self.check_header != CheckHeader::NoHeader && request.headers().has(&self.cookie_name);
        if !cookie_matches && !header_sent {
            return Ok(None);
        }

        Ok(Some(true))
    }

    /// The rest of `isTokenValid()` once the request is known.
    fn is_valid_for(&self, request: &mut Request, token: &CsrfToken) -> Result<bool, Error> {
        let value = token.get_value();
        if value.len() < TOKEN_MIN_LENGTH && value != self.cookie_name {
            self.warning("Invalid double-submit CSRF token.");

            return Ok(false);
        }

        let is_valid_origin = Self::is_valid_origin(request)?;
        if is_valid_origin == Some(false) {
            self.warning("CSRF validation failed: origin info doesn't match.");

            return Ok(false);
        }

        let is_valid_double_submit = self.is_valid_double_submit(request, value)?;
        if is_valid_double_submit == Some(false) {
            return Ok(false);
        }

        if is_valid_origin.is_none() && is_valid_double_submit.is_none() {
            self.warning("CSRF validation failed: double-submit and origin info not found.");

            return Ok(false);
        }
        let is_valid_origin = is_valid_origin == Some(true);
        let is_valid_double_submit = is_valid_double_submit == Some(true);

        // Opportunistically lookup at the session for a previous CSRF validation strategy
        let session = if request.has_previous_session()? {
            Some(request.get_session()?)
        } else {
            None
        };
        let mut previous_csrf_protection = match &session {
            Some(session) => ops::to_int(&without_usage(session.as_ref(), || {
                session.get(&self.cookie_name, Value::Null)
            })?),
            None => 0,
        };
        let shift = if request.is_method_safe()? { 8 } else { 0 };

        if previous_csrf_protection != 0 {
            if !is_valid_origin && (1 & (previous_csrf_protection >> shift)) != 0 {
                self.warning(
                    "CSRF validation failed: origin info was used in a previous request but is now missing.",
                );

                return Ok(false);
            }

            if !is_valid_double_submit && (2 & (previous_csrf_protection >> shift)) != 0 {
                self.warning(
                    "CSRF validation failed: double-submit info was used in a previous request but is now missing.",
                );

                return Ok(false);
            }
        }

        let csrf_protection: i64 = if is_valid_origin && is_valid_double_submit {
            self.debug("CSRF validation accepted using both origin and double-submit info.");
            3
        } else if is_valid_origin {
            self.debug("CSRF validation accepted using origin info.");
            1
        } else {
            self.debug("CSRF validation accepted using double-submit info.");
            2
        };

        if (1 & csrf_protection) != 0 {
            // Persist valid origin for both safe and non-safe requests
            previous_csrf_protection |= 1 | (1 << 8);
        }

        request.attributes_mut().set(
            &self.cookie_name,
            Value::from((csrf_protection << shift) | previous_csrf_protection),
        );

        Ok(true)
    }
}

/// `trigger_deprecation()` of a deprecated method.
fn deprecated(method: &str) {
    symfony_deprecation_contracts::trigger_deprecation(
        b"symfony/security-csrf",
        b"8.1",
        format!(
            "The \"{CLASS}::{method}()\" method is deprecated, use \"Symfony\\Component\\Security\\Csrf\\SameOriginCsrfListener\" instead."
        )
        .as_bytes(),
    );
}

impl CsrfTokenManagerInterface for SameOriginCsrfTokenManager {
    fn get_token(&self, token_id: &str) -> Result<CsrfToken, Error> {
        if let Some(fallback) = self.fallback(token_id) {
            return fallback.get_token(token_id);
        }

        Ok(CsrfToken::new(token_id, Some(&self.cookie_name)))
    }

    fn refresh_token(&self, token_id: &str) -> Result<CsrfToken, Error> {
        if let Some(fallback) = self.fallback(token_id) {
            return fallback.refresh_token(token_id);
        }

        Ok(CsrfToken::new(token_id, Some(&self.cookie_name)))
    }

    fn remove_token(&self, token_id: &str) -> Result<Option<String>, Error> {
        if let Some(fallback) = self.fallback(token_id) {
            return fallback.remove_token(token_id);
        }

        Ok(None)
    }

    fn is_token_valid(&self, token: &CsrfToken) -> Result<bool, Error> {
        if let Some(fallback) = self.fallback(token.get_id()) {
            return fallback.is_token_valid(token);
        }

        let Some(request) = self.request_stack.get_current_request() else {
            self.error("CSRF validation failed: No request found.");

            return Ok(false);
        };

        request.with_mut(|r| self.is_valid_for(r, token))
    }

    fn class(&self) -> &'static str {
        CLASS
    }
}
