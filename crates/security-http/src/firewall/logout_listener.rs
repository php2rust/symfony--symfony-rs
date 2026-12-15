//! Port of Symfony\Component\Security\Http\Firewall\LogoutListener.php:
//! logs the user out on the logout path, after a CSRF check when a token
//! manager is set.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Firewall/LogoutListener.php

use std::sync::Arc;

use php_value::Value;
use symfony_event_dispatcher::EventDispatcherInterface;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_security_core::Error;
use symfony_security_core::authentication::token::storage::TokenStorageInterface;
use symfony_security_core::exception::Class;
use symfony_security_csrf::{CsrfToken, CsrfTokenManagerRef};

use crate::event::LogoutEvent;
use crate::firewall::firewall_listener_interface::FirewallListenerInterface;
use crate::http_utils::HttpUtils;
use crate::parameter_bag_utils;

/// `LogoutListener::class`.
pub const LOGOUT_LISTENER: &str = "Symfony\\Component\\Security\\Http\\Firewall\\LogoutListener";

/// The `$options` of the listener, with upstream's defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogoutOptions {
    /// `csrf_parameter` (`_csrf_token`).
    pub csrf_parameter: String,
    /// `csrf_token_id` (`logout`).
    pub csrf_token_id: String,
    /// `logout_path` (`/logout`); `None` when the option was set to `null`.
    pub logout_path: Option<String>,
}

impl Default for LogoutOptions {
    fn default() -> Self {
        Self {
            csrf_parameter: "_csrf_token".to_owned(),
            csrf_token_id: "logout".to_owned(),
            logout_path: Some("/logout".to_owned()),
        }
    }
}

/// `class LogoutListener extends AbstractListener`.
pub struct LogoutListener {
    token_storage: Arc<dyn TokenStorageInterface>,
    http_utils: Arc<HttpUtils>,
    event_dispatcher: Arc<dyn EventDispatcherInterface>,
    options: LogoutOptions,
    csrf_token_manager: Option<CsrfTokenManagerRef>,
}

fn security(e: Error) -> Throwable {
    Arc::new(e)
}

impl LogoutListener {
    /// `new LogoutListener($tokenStorage, $httpUtils, $eventDispatcher,
    /// $options, $csrfTokenManager)`.
    pub fn new(
        token_storage: Arc<dyn TokenStorageInterface>,
        http_utils: Arc<HttpUtils>,
        event_dispatcher: Arc<dyn EventDispatcherInterface>,
        options: LogoutOptions,
        csrf_token_manager: Option<CsrfTokenManagerRef>,
    ) -> Self {
        Self {
            token_storage,
            http_utils,
            event_dispatcher,
            options,
            csrf_token_manager,
        }
    }

    /// The listener's options.
    pub fn options(&self) -> &LogoutOptions {
        &self.options
    }

    /// `requiresLogout($request)`: whether this request asks for logout.
    ///
    /// # Errors
    ///
    /// What the URL matcher throws.
    pub fn requires_logout(&self, request: &mut Request) -> Result<bool, Throwable> {
        let Some(path) = &self.options.logout_path else {
            return Ok(false);
        };
        self.http_utils.check_request_path(request, path.as_bytes())
    }

    /// The CSRF check of `authenticate()`.
    fn check_csrf_token(&self, request: &RequestHandle) -> Result<(), Throwable> {
        let Some(manager) = &self.csrf_token_manager else {
            return Ok(());
        };

        let csrf_token = request.with_mut(|r| {
            let parameters = r.request().all().clone();
            parameter_bag_utils::get_request_parameter_value(
                r,
                &self.options.csrf_parameter,
                &parameters,
            )
        })?;

        let valid = match &csrf_token {
            Value::String(value) => manager
                .is_token_valid(&CsrfToken::new(
                    &self.options.csrf_token_id,
                    Some(&value.to_string_lossy()),
                ))
                .map_err(|e| security(Error::php("RuntimeException", e.to_string())))?,
            _ => false,
        };
        if !valid {
            return Err(security(Error::new(Class::Logout, "Invalid CSRF token.")));
        }

        Ok(())
    }
}

impl FirewallListenerInterface for LogoutListener {
    fn class(&self) -> &'static str {
        LOGOUT_LISTENER
    }

    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        request.with_mut(|r| self.requires_logout(r)).map(Some)
    }

    /// Performs the logout if requested.
    ///
    /// If a token manager is set, it validates the request's CSRF token.
    fn authenticate(&self, event: &mut RequestEvent) -> Result<(), Throwable> {
        let request = event.get_request().clone();

        self.check_csrf_token(&request)?;

        let token = self.token_storage.get_token().map_err(security)?;
        let mut logout_event = LogoutEvent::new(request, token);
        self.event_dispatcher
            .dispatch(&mut logout_event, None)
            .map_err(Arc::from)?;

        let Some(response) = logout_event.get_response().cloned() else {
            return Err(Arc::new(PhpException::new(
                PhpClass::RuntimeException,
                "No logout listener set the Response, make sure at least the DefaultLogoutListener is registered.",
            )));
        };

        self.token_storage.set_token(None).map_err(security)?;

        event.set_response(response);
        Ok(())
    }

    fn get_priority(&self) -> i64 {
        -127
    }
}
