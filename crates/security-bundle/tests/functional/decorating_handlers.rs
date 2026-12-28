//! The decorating handlers of the `Authenticator` test case
//! (`Tests/Fixtures/DecoratingAuthentication*Handler.php`): they call the
//! decorated handler and add headers that name both.
//!
//! Upstream: symfony/security-bundle Tests/Fixtures/DecoratingAuthenticationFailureHandler.php
//! Upstream: symfony/security-bundle Tests/Fixtures/DecoratingAuthenticationSuccessHandler.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_security_bundle::services::{
    ServiceObject, failure_handler_of, success_handler_of,
};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error as SecurityError;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_http::authentication::{
    AuthenticationFailureHandlerInterface, AuthenticationSuccessHandlerInterface,
};

const SUCCESS_HANDLER: &str =
    "Symfony\\Bundle\\SecurityBundle\\Tests\\Fixtures\\DecoratingAuthenticationSuccessHandler";
const FAILURE_HANDLER: &str =
    "Symfony\\Bundle\\SecurityBundle\\Tests\\Fixtures\\DecoratingAuthenticationFailureHandler";

/// `class DecoratingAuthenticationSuccessHandler`, with the class of
/// `$handler` and the firewall's name it was given.
struct DecoratingSuccessHandler {
    handler: Arc<dyn AuthenticationSuccessHandlerInterface>,
    class: String,
    firewall_name: Mutex<Option<String>>,
}

impl AuthenticationSuccessHandlerInterface for DecoratingSuccessHandler {
    fn set_options(&self, options: &PhpArray) {
        self.handler.set_options(options);
    }

    fn set_firewall_name(&self, firewall_name: &str) {
        self.handler.set_firewall_name(firewall_name);
        *self
            .firewall_name
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(firewall_name.to_owned());
    }

    fn on_authentication_success(
        &self,
        request: &RequestHandle,
        token: &TokenRef,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        let response = self.handler.on_authentication_success(request, token)?;
        if let Some(response) = &response {
            let name = self
                .firewall_name
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            add_headers(
                response,
                &[
                    ("X-Decorated-Handler", &self.class),
                    ("X-Decorating-Handler", SUCCESS_HANDLER),
                    ("X-Firewall-Name", name.as_deref().unwrap_or_default()),
                ],
            )?;
        }
        Ok(response)
    }
}

/// `class DecoratingAuthenticationFailureHandler`.
struct DecoratingFailureHandler {
    handler: Arc<dyn AuthenticationFailureHandlerInterface>,
    class: String,
}

impl AuthenticationFailureHandlerInterface for DecoratingFailureHandler {
    fn set_options(&self, options: &PhpArray) {
        self.handler.set_options(options);
    }

    fn on_authentication_failure(
        &self,
        request: &RequestHandle,
        exception: &SecurityError,
    ) -> Result<ResponseHandle, Throwable> {
        let response = self.handler.on_authentication_failure(request, exception)?;
        add_headers(
            &response,
            &[
                ("X-Decorated-Handler", &self.class),
                ("X-Decorating-Handler", FAILURE_HANDLER),
            ],
        )?;
        Ok(response)
    }
}

/// `$response->headers->add($headers)`.
fn add_headers(response: &ResponseHandle, headers: &[(&str, &str)]) -> Result<(), Throwable> {
    response.with_mut(|response| {
        for (name, value) in headers {
            response
                .headers_mut()
                .set(name.as_bytes(), *value, true)
                .map_err(|e| Arc::new(e) as Throwable)?;
        }
        Ok(())
    })
}

/// The argument `$handler`, with its class.
fn handler_argument<T: ?Sized>(
    arguments: &PhpArray,
    of: fn(&Value) -> Option<Arc<T>>,
) -> Result<(Arc<T>, String), Error> {
    let value = arguments.values().next().cloned().unwrap_or_default();
    let class = value.debug_type();
    of(&value)
        .map(|handler| (handler, class.clone()))
        .ok_or_else(|| {
            Error::new(
                ErrorKind::Other("TypeError".to_owned()),
                format!("$handler: {class} given"),
            )
        })
}

/// Declares the constructors of the two handlers.
pub fn register_services(registry: &mut ClassRegistry) {
    registry.add_implementation(
        ClassMetadata::class(SUCCESS_HANDLER).with_constructor(|arguments| {
            let (handler, class) = handler_argument(arguments, success_handler_of)?;
            let handler: Arc<dyn AuthenticationSuccessHandlerInterface> =
                Arc::new(DecoratingSuccessHandler {
                    handler,
                    class,
                    firewall_name: Mutex::default(),
                });
            Ok(ServiceObject::value(
                SUCCESS_HANDLER,
                &["Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationSuccessHandlerInterface"],
                handler,
            ))
        }),
    );
    registry.add_implementation(
        ClassMetadata::class(FAILURE_HANDLER).with_constructor(|arguments| {
            let (handler, class) = handler_argument(arguments, failure_handler_of)?;
            let handler: Arc<dyn AuthenticationFailureHandlerInterface> =
                Arc::new(DecoratingFailureHandler { handler, class });
            Ok(ServiceObject::value(
                FAILURE_HANDLER,
                &["Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationFailureHandlerInterface"],
                handler,
            ))
        }),
    );
}
