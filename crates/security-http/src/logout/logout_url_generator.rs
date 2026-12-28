//! Port of Symfony\Component\Security\Http\Logout\LogoutUrlGenerator.php:
//! the logout URLs of the firewalls, for templates.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Logout/LogoutUrlGenerator.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_routing::url_generator::ReferenceType;
use symfony_security_core::authentication::token::storage::TokenStorageInterface;
use symfony_security_csrf::csrf_token_manager_interface::CsrfTokenManagerInterface;

use crate::http_utils::UrlGenerator;
use crate::util::UrlForm;
use crate::util::url_parts::UrlParts;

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

/// `$request->getUriForPath($path)` for an absolute URL, else
/// `$request->getBaseUrl().$path`.
pub(crate) fn url_for_path(
    request: &RequestHandle,
    path: &[u8],
    reference_type: ReferenceType,
) -> Result<PhpString, Throwable> {
    request
        .with_mut(|request: &mut Request| {
            if reference_type == ReferenceType::AbsoluteUrl {
                return request.get_uri_for_path(path);
            }
            let mut url = request.get_base_url()?.as_bytes().to_vec();
            url.extend_from_slice(path);
            Ok(PhpString::from(url))
        })
        .map_err(|e: symfony_http_foundation::exception::Error| Arc::new(e) as Throwable)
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

    /// `getLogoutForm($key)`: the action and the hidden fields of a form
    /// triggering the logout.
    ///
    /// Unlike the URLs, this keeps the CSRF token out of the address bar and
    /// suits a logout endpoint restricted to POST requests. The fields hold
    /// the CSRF token when the firewall enables CSRF protection, under its
    /// `csrf_parameter` name, unless the route of the logout path takes it
    /// as a placeholder. Render each field as a hidden input of a form
    /// posted to the action.
    ///
    /// # Errors
    ///
    /// As [`LogoutUrlGenerator::get_logout_path`].
    pub fn get_logout_form(&self, key: Option<&str>) -> Result<UrlForm, Throwable> {
        Ok(self
            .build_parts(key, ReferenceType::AbsolutePath)?
            .into_form())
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
        Ok(self.build_parts(key, reference_type)?.into_url())
    }

    /// `buildParts($key, $referenceType)`.
    fn build_parts(
        &self,
        key: Option<&str>,
        reference_type: ReferenceType,
    ) -> Result<UrlParts, Throwable> {
        let listener = self.get_listener(key)?;
        // `null === $logoutPath` cannot happen: the path is a string here
        let logout_path = listener.logout_path;
        let csrf_parameter = listener.csrf_parameter.as_deref().map(PhpString::from);

        let mut parameters = PhpArray::new();
        if let Some(manager) = &listener.csrf_token_manager {
            let token = manager
                .get_token(listener.csrf_token_id.as_deref().unwrap_or_default())
                .map_err(|e| Arc::new(e) as Throwable)?;
            parameters.insert(
                php2rs_compatibility_tools::value::Key::from(
                    listener.csrf_parameter.as_deref().unwrap_or_default(),
                ),
                Value::String(PhpString::from(token.get_value())),
            );
        }

        if !logout_path.starts_with('/') {
            let Some(router) = &self.router else {
                return Err(logic("Unable to generate the logout URL without a Router."));
            };

            // the route may take the parameters as placeholders, only the
            // others are left over
            let url = router
                .generate(logout_path.as_bytes(), parameters, reference_type)
                .map_err(|e| Arc::new(e) as Throwable)?;
            return Ok(UrlParts::split(&url, csrf_parameter));
        }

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

        Ok(UrlParts {
            url: url_for_path(&request, logout_path.as_bytes(), reference_type)?,
            parameters,
            csrf_parameter,
        })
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
