//! Port of Symfony\Component\Security\Http\Authenticator\HttpBasicAuthenticator.php:
//! authenticates the `PHP_AUTH_USER` and `PHP_AUTH_PW` of a request, and
//! asks for them with a `401` and a `WWW-Authenticate` header.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/HttpBasicAuthenticator.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpString, Value};
use psr_log::{ContextValue, LoggerInterface};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::{TokenRef, UsernamePasswordToken};

use super::debug::UnsupportedReasons;
use super::form_login_authenticator::{UserProviderRef, loader_of, password_upgrade_badge};
use super::passport::Passport;
use super::passport::badge::{AuthenticationMethodBadge, UserBadge};
use super::passport::credentials::PasswordCredentials;
use crate::authentication::authenticator_manager::AuthenticatorInterface;
use crate::entry_point::AuthenticationEntryPointInterface;

/// `HttpBasicAuthenticator::class`.
pub const CLASS: &str = "Symfony\\Component\\Security\\Http\\Authenticator\\HttpBasicAuthenticator";

/// `HttpBasicAuthenticator`.
pub struct HttpBasicAuthenticator {
    realm_name: String,
    user_provider: UserProviderRef,
    logger: Option<Arc<dyn LoggerInterface>>,
}

fn boxed(e: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(e)
}

fn security(e: Error) -> Throwable {
    Arc::new(e)
}

impl HttpBasicAuthenticator {
    /// `new HttpBasicAuthenticator($realmName, $userProvider, $logger)`.
    pub fn new(
        realm_name: impl Into<String>,
        user_provider: UserProviderRef,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            realm_name: realm_name.into(),
            user_provider,
            logger,
        }
    }
}

fn header(request: &RequestHandle, name: &str) -> Option<PhpString> {
    request.with(|r| r.headers().get(name, None))
}

impl AuthenticationEntryPointInterface for HttpBasicAuthenticator {
    fn start(
        &self,
        _request: &RequestHandle,
        _auth_exception: Option<&Error>,
    ) -> Result<Response, Throwable> {
        let mut response = Response::default();
        response
            .headers_mut()
            .set(
                b"WWW-Authenticate",
                format!("Basic realm=\"{}\"", self.realm_name).as_str(),
                true,
            )
            .map_err(boxed)?;
        response.set_status_code(401, None).map_err(boxed)?;
        Ok(response)
    }
}

impl AuthenticatorInterface for HttpBasicAuthenticator {
    fn as_entry_point(&self) -> Option<&dyn AuthenticationEntryPointInterface> {
        Some(self)
    }

    fn class(&self) -> &str {
        CLASS
    }

    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        Ok(Some(request.with(|r| {
            let supported = r.headers().has("PHP_AUTH_USER");
            if !supported {
                UnsupportedReasons::add_to(r, || {
                    "the request has no HTTP basic credentials, as \"PHP_AUTH_USER\" is not set"
                        .to_owned()
                });
            }
            supported
        })))
    }

    fn authenticate(&self, request: &RequestHandle) -> Result<Passport, Throwable> {
        let username = header(request, "PHP_AUTH_USER").unwrap_or_default();
        let password = header(request, "PHP_AUTH_PW").unwrap_or_default();
        let username = String::from_utf8_lossy(username.as_bytes()).into_owned();
        let password = String::from_utf8_lossy(password.as_bytes()).into_owned();

        let user_badge =
            UserBadge::new(&username, Some(loader_of(&self.user_provider)), None, None)
                .map_err(security)?;
        let mut passport = Passport::new(
            user_badge,
            PasswordCredentials::new(password.as_str()),
            vec![Arc::new(AuthenticationMethodBadge::password())],
        );
        if let Some(badge) = password_upgrade_badge(&self.user_provider, &password) {
            passport.add_badge(badge, None);
        }

        Ok(passport)
    }

    fn create_token(
        &self,
        passport: &mut Passport,
        firewall_name: &str,
    ) -> Result<TokenRef, Throwable> {
        let user = passport.get_user().map_err(security)?;
        let roles = user.get_roles();
        let token = UsernamePasswordToken::new(user, firewall_name, roles).map_err(security)?;
        Ok(Arc::new(token))
    }

    fn on_authentication_success(
        &self,
        _request: &RequestHandle,
        _token: &TokenRef,
        _firewall_name: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        Ok(None)
    }

    fn on_authentication_failure(
        &self,
        request: &RequestHandle,
        exception: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        if let Some(logger) = &self.logger {
            let username = header(request, "PHP_AUTH_USER").map_or(Value::Null, Value::String);
            logger.info(
                "Basic authentication failed for user.",
                vec![
                    ("username".to_owned(), ContextValue::from(username)),
                    (
                        "exception".to_owned(),
                        ContextValue::Exception(Arc::new(exception.clone())),
                    ),
                ],
            );
        }

        self.start(request, Some(exception))
            .map(|r| Some(Handle::new(r)))
    }
}
