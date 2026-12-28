//! Port of Symfony\Component\Security\Http\Authentication\DefaultAuthenticationFailureHandler.php:
//! after a failed login, redirects to the failure path (or forwards to
//! it), with the exception in the session (or in the sub-request).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authentication/DefaultAuthenticationFailureHandler.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use psr_log::{LoggerInterface, context};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_security_core::Error;

use super::authentication_handlers::AuthenticationFailureHandlerInterface;
use super::default_authentication_success_handler::{
    boxed, current_url, is_url, merge, option, string_option,
};
use crate::exception_object::ExceptionObject;
use crate::http_utils::HttpUtils;
use crate::parameter_bag_utils;
use crate::security_request_attributes::SecurityRequestAttributes;
use crate::session::session_authentication_strategy::stateful_session;
use crate::util::target_path_trait;

/// `DefaultAuthenticationFailureHandler`.
pub struct DefaultAuthenticationFailureHandler {
    http_kernel: Arc<dyn HttpKernelInterface>,
    http_utils: Arc<HttpUtils>,
    default_options: PhpArray,
    options: Mutex<PhpArray>,
    logger: Option<Arc<dyn LoggerInterface>>,
    firewall_name: Option<String>,
}

/// `$defaultOptions`.
fn default_options() -> PhpArray {
    php_array![
        "failure_path" => Value::Null,
        "failure_forward" => false,
        "login_path" => "/login",
        "failure_path_parameter" => "_failure_path",
        "use_referer" => false,
        "always_use_default_target_path" => false,
    ]
}

impl DefaultAuthenticationFailureHandler {
    /// `new DefaultAuthenticationFailureHandler($httpKernel, $httpUtils,
    /// $options, $logger, $firewallName)`.
    pub fn new(
        http_kernel: Arc<dyn HttpKernelInterface>,
        http_utils: Arc<HttpUtils>,
        options: &PhpArray,
        logger: Option<Arc<dyn LoggerInterface>>,
        firewall_name: Option<String>,
    ) -> Self {
        Self {
            http_kernel,
            http_utils,
            default_options: default_options(),
            options: Mutex::new(merge(default_options(), options)),
            logger,
            firewall_name,
        }
    }

    /// `new` of a subclass that redefines the `$defaultOptions`: the option
    /// names it leaves out count as absent.
    #[must_use]
    pub fn with_default_options(mut self, default_options: PhpArray, options: &PhpArray) -> Self {
        self.options = Mutex::new(merge(default_options.clone(), options));
        self.default_options = default_options;
        self
    }

    /// Saves the page the login form was submitted from as the target
    /// path, so that a later successful login goes back to it.
    fn save_referer(&self, request: &RequestHandle, options: &PhpArray) -> Result<(), Throwable> {
        let Some(firewall_name) = &self.firewall_name else {
            return Ok(());
        };
        if !option(options, "use_referer").is_truthy()
            || option(options, "always_use_default_target_path").is_truthy()
            || !request.with(|r| r.has_session(false))
        {
            return Ok(());
        }
        let Some(session) = stateful_session(request)? else {
            return Ok(());
        };
        if target_path_trait::get_target_path(&*session, firewall_name)
            .map_err(boxed)?
            .is_some_and(|target_path| target_path.is_truthy())
        {
            return Ok(());
        }

        let login_path = string_option(options, "login_path");
        let referer = request.with_mut(|r| -> Result<_, Throwable> {
            let referer = r.headers().get("Referer", None).unwrap_or_default();
            let referer = referer
                .as_bytes()
                .split(|&b| b == b'?')
                .next()
                .unwrap_or_default()
                .to_vec();
            let login_url = self.http_utils.generate_uri(r, login_path.as_bytes())?;
            let current_url = current_url(r)?;
            // '#^https?://'.preg_quote($request->getHttpHost(), '#').'/#i'
            let host = r.get_http_host().map_err(boxed)?;
            let same_host = ["http://", "https://"].iter().any(|scheme| {
                let mut prefix = scheme.as_bytes().to_vec();
                prefix.extend_from_slice(host.as_bytes());
                prefix.push(b'/');
                referer
                    .get(..prefix.len())
                    .is_some_and(|start| start.eq_ignore_ascii_case(&prefix))
            });
            Ok(
                (same_host && login_url.as_bytes() != referer.as_slice() && current_url != referer)
                    .then_some(referer),
            )
        })?;
        if let Some(referer) = referer {
            target_path_trait::save_target_path(&*session, firewall_name, referer)
                .map_err(boxed)?;
        }

        Ok(())
    }

    /// `getOptions()`.
    pub fn get_options(&self) -> PhpArray {
        self.options
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `setOptions($options)`.
    pub fn set_options(&self, options: &PhpArray) {
        *self.options.lock().unwrap_or_else(PoisonError::into_inner) =
            merge(self.default_options.clone(), options);
    }
}

impl AuthenticationFailureHandlerInterface for DefaultAuthenticationFailureHandler {
    fn set_options(&self, options: &PhpArray) {
        Self::set_options(self, options);
    }

    fn on_authentication_failure(
        &self,
        request: &RequestHandle,
        exception: &Error,
    ) -> Result<ResponseHandle, Throwable> {
        let mut options = self.get_options();
        self.save_referer(request, &options)?;

        if option(&options, "failure_forward").is_truthy() {
            if option(&options, "failure_path").is_null() {
                options.insert("failure_path", option(&options, "login_path"));
            }
            let failure_path = string_option(&options, "failure_path");
            if let Some(logger) = &self.logger {
                logger.debug(
                    "Authentication failure, forward triggered.",
                    context([("failure_path", Value::String(failure_path.clone()))]),
                );
            }
            let mut sub_request =
                request.with_mut(|r| self.http_utils.create_request(r, failure_path.as_bytes()))?;
            sub_request.attributes_mut().set(
                SecurityRequestAttributes::AUTHENTICATION_ERROR,
                ExceptionObject::value(exception.clone()),
            );

            return self.http_kernel.handle(
                &Handle::new(sub_request),
                <dyn HttpKernelInterface>::SUB_REQUEST,
                true,
            );
        }

        let parameter = string_option(&options, "failure_path_parameter");
        let parameter = String::from_utf8_lossy(parameter.as_bytes()).into_owned();
        let failure_url = request.with_mut(|r| {
            parameter_bag_utils::get_request_parameter_value(r, &parameter, &PhpArray::new())
        })?;
        if let Value::String(url) = &failure_url
            && is_url(url.as_bytes())
        {
            options.insert("failure_path", failure_url.clone());
        } else if let Some(logger) = &self.logger
            && failure_url.is_truthy()
        {
            logger.debug(
                &format!("Ignoring query parameter \"{parameter}\": not a valid URL."),
                Vec::new(),
            );
        }

        if option(&options, "failure_path").is_null() {
            options.insert("failure_path", option(&options, "login_path"));
        }
        let failure_path = string_option(&options, "failure_path");

        if let Some(logger) = &self.logger {
            logger.debug(
                "Authentication failure, redirect triggered.",
                context([("failure_path", Value::String(failure_path.clone()))]),
            );
        }

        if let Some(session) = stateful_session(request)? {
            session
                .set(
                    SecurityRequestAttributes::AUTHENTICATION_ERROR,
                    ExceptionObject::value(exception.clone()),
                )
                .map_err(boxed)?;
        }

        request.with_mut(|r| {
            let response =
                self.http_utils
                    .create_redirect_response(r, failure_path.as_bytes(), 302)?;
            Ok(Handle::new(Response::from(response)))
        })
    }
}
