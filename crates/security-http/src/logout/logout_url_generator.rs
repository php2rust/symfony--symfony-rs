//! Port of Symfony\Component\Security\Http\Logout\LogoutUrlGenerator.php:
//! the logout URLs of the firewalls, for templates.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Logout/LogoutUrlGenerator.php

use std::sync::{Arc, Mutex, PoisonError};

use php_value::url::http_build_query;
use php_value::{PhpArray, PhpString, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_routing::url_generator::ReferenceType;
use symfony_security_core::authentication::token::storage::TokenStorageInterface;
use symfony_security_csrf::csrf_token_manager_interface::CsrfTokenManagerInterface;

use crate::http_utils::UrlGenerator;

/// `LogoutUrlGenerator::class`.
pub const LOGOUT_URL_GENERATOR: &str =
    "Symfony\\Component\\Security\\Http\\Logout\\LogoutUrlGenerator";

/// A registered listener: `[$logoutPath, $csrfTokenId, $csrfParameter,
/// $csrfTokenManager, $context]`.
#[derive(Clone)]
struct RegisteredLogout {
    logout_path: String,
    csrf_token_id: Option<String>,
    csrf_parameter: Option<String>,
    csrf_token_manager: Option<Arc<dyn CsrfTokenManagerInterface>>,
    context: Option<String>,
}

#[derive(Default)]
struct State {
    /// `$this->listeners`, in registration order.
    listeners: Vec<(String, RegisteredLogout)>,
    current_firewall_name: Option<String>,
    current_firewall_context: Option<String>,
}

/// `class LogoutUrlGenerator implements ResetInterface`.
#[derive(Default)]
pub struct LogoutUrlGenerator {
    request_stack: Option<RequestStack>,
    router: Option<Arc<dyn UrlGenerator>>,
    token_storage: Option<Arc<dyn TokenStorageInterface>>,
    state: Mutex<State>,
}

fn invalid_argument(message: impl Into<PhpString>) -> Throwable {
    PhpException::new(PhpClass::InvalidArgumentException, message).throwable()
}

fn logic(message: &str) -> Throwable {
    PhpException::new(PhpClass::LogicException, message).throwable()
}

fn boxed(e: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(e)
}

impl LogoutUrlGenerator {
    /// `new LogoutUrlGenerator($requestStack, $router, $tokenStorage)`.
    pub fn new(
        request_stack: Option<RequestStack>,
        router: Option<Arc<dyn UrlGenerator>>,
        token_storage: Option<Arc<dyn TokenStorageInterface>>,
    ) -> Self {
        Self {
            request_stack,
            router,
            token_storage,
            state: Mutex::default(),
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `registerListener($key, $logoutPath, $csrfTokenId, $csrfParameter,
    /// $csrfTokenManager, $context)`: registers a firewall's
    /// `LogoutListener`, allowing its URL to be generated.
    pub fn register_listener(
        &self,
        key: &str,
        logout_path: &str,
        csrf_token_id: Option<&str>,
        csrf_parameter: Option<&str>,
        csrf_token_manager: Option<Arc<dyn CsrfTokenManagerInterface>>,
        context: Option<&str>,
    ) {
        let listener = RegisteredLogout {
            logout_path: logout_path.to_owned(),
            csrf_token_id: csrf_token_id.map(str::to_owned),
            csrf_parameter: csrf_parameter.map(str::to_owned),
            csrf_token_manager,
            context: context.map(str::to_owned),
        };
        let mut state = self.state();
        match state.listeners.iter_mut().find(|(k, _)| k == key) {
            Some((_, existing)) => *existing = listener,
            None => state.listeners.push((key.to_owned(), listener)),
        }
    }

    /// `getLogoutPath($key)`: the absolute logout path for the firewall.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` when no listener is found, a
    /// `\LogicException` when the URL cannot be generated.
    pub fn get_logout_path(&self, key: Option<&str>) -> Result<PhpString, Throwable> {
        self.generate_logout_url(key, ReferenceType::AbsolutePath)
    }

    /// `getLogoutUrl($key)`: the absolute logout URL for the firewall.
    ///
    /// # Errors
    ///
    /// As [`LogoutUrlGenerator::get_logout_path`].
    pub fn get_logout_url(&self, key: Option<&str>) -> Result<PhpString, Throwable> {
        self.generate_logout_url(key, ReferenceType::AbsoluteUrl)
    }

    /// `setCurrentFirewall($key, $context)`.
    pub fn set_current_firewall(&self, key: Option<&str>, context: Option<&str>) {
        let mut state = self.state();
        state.current_firewall_name = key.map(str::to_owned);
        state.current_firewall_context = context.map(str::to_owned);
    }

    /// `reset()`.
    pub fn reset(&self) {
        self.set_current_firewall(None, None);
    }

    /// `generateLogoutUrl($key, $referenceType)`.
    fn generate_logout_url(
        &self,
        key: Option<&str>,
        reference_type: ReferenceType,
    ) -> Result<PhpString, Throwable> {
        let listener = self.get_listener(key)?;
        // `null === $logoutPath` cannot happen: the path is a string here
        let logout_path = listener.logout_path;

        let mut parameters = PhpArray::new();
        if let Some(manager) = &listener.csrf_token_manager {
            let token = manager
                .get_token(listener.csrf_token_id.as_deref().unwrap_or_default())
                .map_err(|e| Arc::new(e) as Throwable)?;
            parameters.insert(
                php_value::Key::from(listener.csrf_parameter.as_deref().unwrap_or_default()),
                Value::String(PhpString::from(token.get_value())),
            );
        }

        if logout_path.starts_with('/') {
            let Some(request_stack) = &self.request_stack else {
                return Err(logic(
                    "Unable to generate the logout URL without a RequestStack.",
                ));
            };

            let Some(request) = request_stack.get_current_request() else {
                return Err(logic(
                    "Unable to generate the logout URL without a Request.",
                ));
            };

            let mut url = request
                .with_mut(|request: &mut Request| {
                    if reference_type == ReferenceType::AbsoluteUrl {
                        request
                            .get_uri_for_path(logout_path.as_bytes())
                            .map(|url| url.as_bytes().to_vec())
                    } else {
                        request.get_base_url().map(|base_url| {
                            let mut url = base_url.as_bytes().to_vec();
                            url.extend_from_slice(logout_path.as_bytes());
                            url
                        })
                    }
                })
                .map_err(boxed)?;

            if !parameters.is_empty() {
                url.push(b'?');
                url.extend(http_build_query(&parameters, b"&").unwrap_or_default());
            }

            return Ok(PhpString::from(url));
        }

        let Some(router) = &self.router else {
            return Err(logic("Unable to generate the logout URL without a Router."));
        };

        router
            .generate(logout_path.as_bytes(), parameters, reference_type)
            .map_err(|e| Arc::new(e) as Throwable)
    }

    /// `getListener($key)`.
    fn get_listener(&self, key: Option<&str>) -> Result<RegisteredLogout, Throwable> {
        let find = |key: &str| {
            self.state()
                .listeners
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, listener)| listener.clone())
        };

        if let Some(key) = key {
            return find(key).ok_or_else(|| {
                invalid_argument(format!(
                    "No LogoutListener found for firewall key \"{key}\"."
                ))
            });
        }

        // Fetch the current provider key from token, if possible
        if let Some(token_storage) = &self.token_storage
            && let Some(token) = token_storage
                .get_token()
                .map_err(|e| Arc::new(e) as Throwable)?
            && let Some(key) = token.firewall_name()
            && let Some(listener) = find(&key)
        {
            return Ok(listener);
        }

        let state = self.state();
        // Fetch from injected current firewall information, if possible
        let current = state.current_firewall_name.as_deref().unwrap_or_default();
        if let Some((_, listener)) = state.listeners.iter().find(|(k, _)| k == current) {
            return Ok(listener.clone());
        }

        if let Some((_, listener)) = state.listeners.iter().find(|(_, listener)| {
            listener.context.is_some() && listener.context == state.current_firewall_context
        }) {
            return Ok(listener.clone());
        }

        if state.current_firewall_name.is_none() {
            return Err(invalid_argument(
                "This request is not behind a firewall, pass the firewall name manually to generate a logout URL.",
            ));
        }

        Err(invalid_argument(
            "Unable to find logout in the current firewall, pass the firewall name manually to generate a logout URL.",
        ))
    }
}
