//! Port of Symfony\Component\Security\Http\Authentication\DefaultAuthenticationFailureHandler.php:
//! after a failed login, redirects to the failure path (or forwards to
//! it), with the exception in the session (or in the sub-request).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authentication/DefaultAuthenticationFailureHandler.php

use std::sync::{Arc, Mutex, PoisonError};

use php_value::{Handle, PhpArray, Value, php_array};
use psr_log::{LoggerInterface, context};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_security_core::Error;

use super::authentication_handlers::AuthenticationFailureHandlerInterface;
use super::default_authentication_success_handler::{boxed, is_url, merge, option, string_option};
use crate::exception_object::ExceptionObject;
use crate::http_utils::HttpUtils;
use crate::parameter_bag_utils;
use crate::security_request_attributes::SecurityRequestAttributes;

/// `DefaultAuthenticationFailureHandler`.
pub struct DefaultAuthenticationFailureHandler {
    http_kernel: Arc<dyn HttpKernelInterface>,
    http_utils: Arc<HttpUtils>,
    options: Mutex<PhpArray>,
    logger: Option<Arc<dyn LoggerInterface>>,
}

/// `$defaultOptions`.
fn default_options() -> PhpArray {
    php_array![
        "failure_path" => Value::Null,
        "failure_forward" => false,
        "login_path" => "/login",
        "failure_path_parameter" => "_failure_path",
    ]
}

impl DefaultAuthenticationFailureHandler {
    /// `new DefaultAuthenticationFailureHandler($httpKernel, $httpUtils,
    /// $options, $logger)`.
    pub fn new(
        http_kernel: Arc<dyn HttpKernelInterface>,
        http_utils: Arc<HttpUtils>,
        options: &PhpArray,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            http_kernel,
            http_utils,
            options: Mutex::new(merge(default_options(), options)),
            logger,
        }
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
            merge(default_options(), options);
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

        request.with_mut(|r| {
            if !r
                .attributes()
                .get_boolean("_stateless", false)
                .map_err(boxed)?
            {
                r.get_session()
                    .map_err(boxed)?
                    .set(
                        SecurityRequestAttributes::AUTHENTICATION_ERROR,
                        ExceptionObject::value(exception.clone()),
                    )
                    .map_err(boxed)?;
            }

            let response =
                self.http_utils
                    .create_redirect_response(r, failure_path.as_bytes(), 302)?;
            Ok(Handle::new(Response::from(response)))
        })
    }
}
