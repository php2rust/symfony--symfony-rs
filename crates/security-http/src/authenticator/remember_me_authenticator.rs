//! Port of Symfony\Component\Security\Http\Authenticator\RememberMeAuthenticator.php:
//! authenticates the user with the remember-me cookie, through the
//! remember-me handler.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/RememberMeAuthenticator.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use psr_log::{ContextValue, LoggerInterface};
use symfony_http_foundation::cookie_object::CookieObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::storage::TokenStorageInterface;
use symfony_security_core::authentication::token::{RememberMeToken, TokenRef};

use super::debug::UnsupportedReasons;
use super::passport::Passport;
use super::passport::badge::UserBadge;
use crate::authentication::authenticator_manager::AuthenticatorInterface;
use crate::remember_me::response_listener::COOKIE_ATTR_NAME;
use crate::remember_me::{RememberMeDetails, RememberMeHandlerInterface};

/// `RememberMeAuthenticator::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\RememberMeAuthenticator";

/// `class RememberMeAuthenticator implements
/// InteractiveAuthenticatorInterface`.
pub struct RememberMeAuthenticator {
    remember_me_handler: Arc<dyn RememberMeHandlerInterface>,
    token_storage: Arc<dyn TokenStorageInterface>,
    cookie_name: String,
    logger: Option<Arc<dyn LoggerInterface>>,
}

fn security(e: Error) -> Throwable {
    Arc::new(e)
}

fn unsupported(request: &RequestHandle, reason: impl FnOnce() -> String) {
    request.with(|r| UnsupportedReasons::add_to(r, reason));
}

impl RememberMeAuthenticator {
    /// `new RememberMeAuthenticator($rememberMeHandler, $tokenStorage,
    /// $cookieName, $logger)`.
    pub fn new(
        remember_me_handler: Arc<dyn RememberMeHandlerInterface>,
        token_storage: Arc<dyn TokenStorageInterface>,
        cookie_name: &str,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            remember_me_handler,
            token_storage,
            cookie_name: cookie_name.to_owned(),
            logger,
        }
    }
}

impl AuthenticatorInterface for RememberMeAuthenticator {
    fn class(&self) -> &str {
        CLASS
    }

    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        // do not overwrite already stored tokens (i.e. from the session)
        if self.token_storage.get_token().map_err(security)?.is_some() {
            unsupported(request, || {
                "a token is already stored, so the request is already authenticated".to_owned()
            });
            return Ok(Some(false));
        }

        let (cleared, cookie) = request.with(|r| {
            let attribute = r.attributes().get(COOKIE_ATTR_NAME, Value::Null);
            let cleared = CookieObject::cookie(&attribute).is_some_and(|c| c.value().is_none());
            let cookie = r
                .cookies()
                .all()
                .get(&php2rs_compatibility_tools::value::Key::from(
                    self.cookie_name.as_str(),
                ))
                .cloned();
            (cleared, cookie)
        });
        if cleared {
            unsupported(request, || {
                format!(
                    "the \"{}\" cookie is being cleared by this request",
                    self.cookie_name
                )
            });
            return Ok(Some(false));
        }

        let Some(cookie) = cookie else {
            unsupported(request, || {
                format!("the request has no \"{}\" cookie", self.cookie_name)
            });
            return Ok(Some(false));
        };

        // `!\is_scalar($cookie ?: null)`
        let scalar = cookie.is_truthy()
            && matches!(
                cookie,
                Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
            );
        if !scalar {
            unsupported(request, || {
                format!(
                    "the \"{}\" cookie is empty or not a scalar",
                    self.cookie_name
                )
            });
            return Ok(Some(false));
        }

        if let Some(logger) = &self.logger {
            logger.debug("Remember-me cookie detected.", Vec::new());
        }

        // the `null` return value indicates that this authenticator
        // supports lazy firewalls
        Ok(None)
    }

    fn authenticate(&self, request: &RequestHandle) -> Result<Passport, Throwable> {
        let raw_cookie = request
            .with(|r| r.cookies().get(&self.cookie_name, Value::Null))
            .map_err(|e| Arc::new(e) as Throwable)?;
        if !raw_cookie.is_truthy() {
            return Err(security(Error::php(
                "LogicException",
                "No remember-me cookie is found.",
            )));
        }
        let raw_cookie = php2rs_compatibility_tools::value::ops::to_string(&raw_cookie)
            .map_err(|e| security(Error::thrown(e)))?;

        let remember_me_cookie =
            RememberMeDetails::from_raw_cookie(&raw_cookie.to_string_lossy()).map_err(security)?;

        let handler = Arc::clone(&self.remember_me_handler);
        let details = remember_me_cookie.clone();
        let user_badge =
            UserBadge::with_loader(remember_me_cookie.get_user_identifier(), move |_, _| {
                handler.consume_remember_me_cookie(&details).map(Some)
            })
            .map_err(security)?;

        Ok(Passport::self_validating(user_badge, Vec::new()))
    }

    fn create_token(
        &self,
        passport: &mut Passport,
        firewall_name: &str,
    ) -> Result<TokenRef, Throwable> {
        let user = passport.get_user().map_err(security)?;
        Ok(RememberMeToken::new(user, firewall_name)
            .map_err(security)?
            .into_ref())
    }

    fn on_authentication_success(
        &self,
        _request: &RequestHandle,
        _token: &TokenRef,
        _firewall_name: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        // let the original request continue
        Ok(None)
    }

    fn on_authentication_failure(
        &self,
        _request: &RequestHandle,
        exception: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        if let Some(logger) = &self.logger {
            let context = || {
                vec![(
                    "exception".to_owned(),
                    ContextValue::Exception(Arc::new(exception.clone())),
                )]
            };
            if exception.is_a("UserNotFoundException") {
                logger.info("User for remember-me cookie not found.", context());
            } else if exception.is_a("UnsupportedUserException") {
                logger.warning(
                    "User class for remember-me cookie not supported.",
                    context(),
                );
            } else if !exception.is_a("CookieTheftException") {
                logger.debug("Remember me authentication failed.", context());
            }
        }

        Ok(None)
    }

    fn is_interactive(&self) -> bool {
        true
    }
}
