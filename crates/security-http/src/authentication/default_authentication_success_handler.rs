//! Port of Symfony\Component\Security\Http\Authentication\DefaultAuthenticationSuccessHandler.php:
//! redirects after a login to the target path (a request parameter, the
//! path the firewall saved in the session, the referer when enabled), or
//! to the default target path.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authentication/DefaultAuthenticationSuccessHandler.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::url::parse_url;
use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, PhpString, Value, php_array};
use psr_log::LoggerInterface;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::authentication::token::TokenRef;

use super::authentication_handlers::AuthenticationSuccessHandlerInterface;
use crate::http_utils::HttpUtils;
use crate::parameter_bag_utils;
use crate::session::session_authentication_strategy::stateful_session;
use crate::util::target_path_trait;

/// `DefaultAuthenticationSuccessHandler`.
pub struct DefaultAuthenticationSuccessHandler {
    http_utils: Arc<HttpUtils>,
    options: Mutex<PhpArray>,
    firewall_name: Mutex<Option<String>>,
    logger: Option<Arc<dyn LoggerInterface>>,
}

/// `$defaultOptions`.
fn default_options() -> PhpArray {
    php_array![
        "always_use_default_target_path" => false,
        "default_target_path" => "/",
        "login_path" => "/login",
        "target_path_parameter" => "_target_path",
        "use_referer" => false,
    ]
}

/// `array_merge($defaults, $options)` for string keys.
pub(crate) fn merge(mut defaults: PhpArray, options: &PhpArray) -> PhpArray {
    for (key, value) in options.iter() {
        defaults.insert(key.clone(), value.clone());
    }
    defaults
}

pub(crate) fn boxed(e: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(e)
}

/// `$options[$key]`.
pub(crate) fn option(options: &PhpArray, key: &str) -> Value {
    options
        .get(&Key::from_bytes(key.as_bytes()))
        .cloned()
        .unwrap_or(Value::Null)
}

/// `(string) $options[$key]`.
pub(crate) fn string_option(options: &PhpArray, key: &str) -> PhpString {
    option(options, key).to_php_string().unwrap_or_default()
}

/// Whether `$url` is a path, or a URL with a scheme that starts with `http`
/// and a host.
pub(crate) fn is_url(url: &[u8]) -> bool {
    url.starts_with(b"/")
        || (url.starts_with(b"http")
            && parse_url(url).is_some_and(|url| url.scheme.is_some() && url.host.is_some()))
}

/// `$request->getSchemeAndHttpHost().$request->getBaseUrl().$request->getPathInfo()`.
pub(crate) fn current_url(request: &mut Request) -> Result<Vec<u8>, Throwable> {
    let mut url = request
        .get_scheme_and_http_host()
        .map_err(boxed)?
        .as_bytes()
        .to_vec();
    url.extend_from_slice(request.get_base_url().map_err(boxed)?.as_bytes());
    url.extend_from_slice(request.get_path_info().map_err(boxed)?.as_bytes());
    Ok(url)
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl DefaultAuthenticationSuccessHandler {
    /// `new DefaultAuthenticationSuccessHandler($httpUtils, $options,
    /// $logger)`.
    pub fn new(
        http_utils: Arc<HttpUtils>,
        options: &PhpArray,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            http_utils,
            options: Mutex::new(merge(default_options(), options)),
            firewall_name: Mutex::new(None),
            logger,
        }
    }

    /// `getOptions()`.
    pub fn get_options(&self) -> PhpArray {
        lock(&self.options).clone()
    }

    /// `setOptions($options)`.
    pub fn set_options(&self, options: &PhpArray) {
        *lock(&self.options) = merge(default_options(), options);
    }

    /// `getFirewallName()`.
    pub fn get_firewall_name(&self) -> Option<String> {
        lock(&self.firewall_name).clone()
    }

    /// `setFirewallName($firewallName)`.
    pub fn set_firewall_name(&self, firewall_name: &str) {
        *lock(&self.firewall_name) = Some(firewall_name.to_owned());
    }

    /// `determineTargetUrl($request)`.
    fn determine_target_url(&self, request: &RequestHandle) -> Result<PhpString, Throwable> {
        let options = self.get_options();
        if option(&options, "always_use_default_target_path").is_truthy() {
            return Ok(string_option(&options, "default_target_path"));
        }

        let parameter = string_option(&options, "target_path_parameter");
        let parameter = String::from_utf8_lossy(parameter.as_bytes()).into_owned();
        let target_url = request.with_mut(|request| {
            parameter_bag_utils::get_request_parameter_value(request, &parameter, &PhpArray::new())
        })?;
        if let Value::String(url) = &target_url
            && is_url(url.as_bytes())
        {
            return Ok(url.clone());
        }

        if let Some(logger) = &self.logger
            && target_url.is_truthy()
        {
            logger.debug(
                &format!("Ignoring query parameter \"{parameter}\": not a valid URL."),
                Vec::new(),
            );
        }

        if let Some(firewall_name) = self.get_firewall_name()
            && let Some(session) = stateful_session(request)?
            && let Some(url) = target_path_trait::get_target_path(&*session, &firewall_name)
                .map_err(boxed)?
                .filter(Value::is_truthy)
        {
            target_path_trait::remove_target_path(&*session, &firewall_name).map_err(boxed)?;
            return Ok(url.to_php_string().unwrap_or_default());
        }

        if option(&options, "use_referer").is_truthy()
            && let Some(referer) = request.with(|request| request.headers().get("Referer", None))
        {
            let mut target_url = referer.as_bytes().to_vec();
            if let Some(pos) = target_url.iter().position(|&b| b == b'?') {
                target_url.truncate(pos);
            }
            let login_path = string_option(&options, "login_path");
            if !target_url.is_empty()
                && request.with_mut(|request| -> Result<_, Throwable> {
                    let login_url = self
                        .http_utils
                        .generate_uri(request, login_path.as_bytes())?;
                    Ok(login_url.as_bytes() != target_url.as_slice()
                        && current_url(request)? != target_url)
                })?
            {
                return Ok(PhpString::from(target_url));
            }
        }

        Ok(string_option(&options, "default_target_path"))
    }
}

impl AuthenticationSuccessHandlerInterface for DefaultAuthenticationSuccessHandler {
    fn on_authentication_success(
        &self,
        request: &RequestHandle,
        _token: &TokenRef,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        let target_url = self.determine_target_url(request)?;
        request.with_mut(|request| {
            let response =
                self.http_utils
                    .create_redirect_response(request, target_url.as_bytes(), 302)?;
            Ok(Some(Handle::new(Response::from(response))))
        })
    }

    fn set_options(&self, options: &PhpArray) {
        Self::set_options(self, options);
    }

    fn set_firewall_name(&self, firewall_name: &str) {
        Self::set_firewall_name(self, firewall_name);
    }
}
