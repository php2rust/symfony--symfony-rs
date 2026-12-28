//! Port of Symfony\Component\Security\Http\Authenticator\LoginLinkAuthenticator.php:
//! authenticates a user with the login link of the request.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/LoginLinkAuthenticator.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;

use super::abstract_authenticator;
use super::debug::UnsupportedReasons;
use super::form_login_authenticator::path_mismatch;
use super::passport::Passport;
use super::passport::badge::{RememberMeBadge, UserBadge};
use crate::authentication::authenticator_manager::AuthenticatorInterface;
use crate::authentication::{
    AuthenticationFailureHandlerInterface, AuthenticationSuccessHandlerInterface,
};
use crate::http_utils::HttpUtils;
use crate::login_link::LoginLinkHandlerInterface;
use crate::login_link::exception::{
    INVALID_LOGIN_LINK_EXCEPTION_INTERFACE, invalid_login_link_authentication,
};

/// `LoginLinkAuthenticator::class`.
pub const CLASS: &str = "Symfony\\Component\\Security\\Http\\Authenticator\\LoginLinkAuthenticator";

/// `final class LoginLinkAuthenticator extends AbstractAuthenticator
/// implements InteractiveAuthenticatorInterface`.
pub struct LoginLinkAuthenticator {
    login_link_handler: Arc<dyn LoginLinkHandlerInterface>,
    http_utils: Arc<HttpUtils>,
    success_handler: Arc<dyn AuthenticationSuccessHandlerInterface>,
    failure_handler: Arc<dyn AuthenticationFailureHandlerInterface>,
    check_route: Option<String>,
    check_post_only: bool,
}

fn security(e: Error) -> Throwable {
    Arc::new(e)
}

fn boxed(e: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(e)
}

impl LoginLinkAuthenticator {
    /// `new LoginLinkAuthenticator($loginLinkHandler, $httpUtils,
    /// $successHandler, $failureHandler, $options)`: the options
    /// `check_route` and `check_post_only` (`false`).
    pub fn new(
        login_link_handler: Arc<dyn LoginLinkHandlerInterface>,
        http_utils: Arc<HttpUtils>,
        success_handler: Arc<dyn AuthenticationSuccessHandlerInterface>,
        failure_handler: Arc<dyn AuthenticationFailureHandlerInterface>,
        check_route: Option<&str>,
        check_post_only: bool,
    ) -> Self {
        Self {
            login_link_handler,
            http_utils,
            success_handler,
            failure_handler,
            check_route: check_route.map(str::to_owned),
            check_post_only,
        }
    }
}

impl AuthenticatorInterface for LoginLinkAuthenticator {
    fn is_interactive(&self) -> bool {
        true
    }

    fn class(&self) -> &str {
        CLASS
    }

    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        request.with_mut(|r: &mut Request| {
            if self.check_post_only && !r.is_method("POST").map_err(boxed)? {
                let method = r.get_method().map_err(boxed)?;
                UnsupportedReasons::add_to(r, || {
                    format!(
                        "the request method is \"{}\", and the \"check_post_only\" option requires POST",
                        method.to_string_lossy()
                    )
                });
                return Ok(Some(false));
            }
            let check_route = self.check_route.as_deref().unwrap_or_default();
            if !self
                .http_utils
                .check_request_path(r, check_route.as_bytes())?
            {
                let path = r.get_path_info().map_err(boxed)?;
                UnsupportedReasons::add_to(r, || path_mismatch(&path, "check_route", check_route));
                return Ok(Some(false));
            }
            Ok(Some(true))
        })
    }

    fn authenticate(&self, request: &RequestHandle) -> Result<Passport, Throwable> {
        let username = request.with_mut(|r: &mut Request| -> Result<Value, Throwable> {
            let username = r.query().get("user", Value::Null).map_err(boxed)?;
            if !username.is_null() {
                return Ok(username);
            }
            let method = r.get_method().map_err(boxed)?;
            if matches!(method.as_bytes(), b"GET" | b"HEAD") {
                return Ok(Value::Null);
            }
            r.request().get("user", Value::Null).map_err(boxed)
        })?;
        if username.is_null() || username.identical(&Value::from("")) {
            return Err(security(invalid_login_link_authentication(
                "Missing user from link.",
                None,
            )));
        }
        let Value::String(username) = username else {
            return Err(security(invalid_login_link_authentication(
                "Invalid user from link.",
                None,
            )));
        };
        let username = username.to_string_lossy().into_owned();

        let handler = Arc::clone(&self.login_link_handler);
        let request = request.clone();
        let user_badge = UserBadge::new(
            &username,
            Some(Arc::new(
                move |_identifier: &str, _attributes: Option<&PhpArray>| match handler
                    .consume_login_link(&request)
                {
                    Ok(user) => Ok(Some(user)),
                    Err(e) if e.is_a(INVALID_LOGIN_LINK_EXCEPTION_INTERFACE) => {
                        Err(invalid_login_link_authentication(
                            "Login link could not be validated.",
                            Some(e),
                        ))
                    }
                    Err(e) => Err(e),
                },
            )),
            None,
            None,
        )
        .map_err(security)?;

        Ok(Passport::self_validating(
            user_badge,
            vec![Arc::new(RememberMeBadge::new(PhpArray::new()))],
        ))
    }

    fn create_token(
        &self,
        passport: &mut Passport,
        firewall_name: &str,
    ) -> Result<TokenRef, Throwable> {
        abstract_authenticator::create_token(passport, firewall_name)
    }

    fn on_authentication_success(
        &self,
        request: &RequestHandle,
        token: &TokenRef,
        _firewall_name: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        self.success_handler
            .on_authentication_success(request, token)
    }

    fn on_authentication_failure(
        &self,
        request: &RequestHandle,
        exception: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        self.failure_handler
            .on_authentication_failure(request, exception)
            .map(Some)
    }
}
