//! Port of Symfony\Component\Security\Http\Firewall\ExceptionListener.php:
//! turns the security exceptions a request throws (authentication, access
//! denied, lazy response, logout) into responses.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Firewall/ExceptionListener.php

use std::sync::{Arc, Weak};

use php_value::{Handle, PhpArray, PhpString};
use psr_log::{ContextValue, LoggerInterface};
use symfony_event_dispatcher::{
    Callable, Closure, EventDispatcherInterface, EventObject, Listener, UndefinedMethod,
};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::event::ExceptionEvent;
use symfony_http_kernel::exception::{
    HttpArgs, HttpException, PhpClass, PhpException, Throwable, instance_of,
};
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelEvents};
use symfony_security_core::Error;
use symfony_security_core::authentication::authentication_trust_resolver::AuthenticationTrustResolverInterface;
use symfony_security_core::authentication::token::storage::TokenStorageInterface;
use symfony_security_core::exception::Class;

use crate::authorization::AccessDeniedHandlerInterface;
use crate::entry_point::{AuthenticationEntryPointInterface, NotAnEntryPointException};
use crate::exception_object::ExceptionObject;
use crate::firewall_map::RegisteredListener;
use crate::http_utils::HttpUtils;
use crate::security_request_attributes::SecurityRequestAttributes;
use crate::util::target_path_trait::save_target_path;

/// `ExceptionListener::class`.
pub const EXCEPTION_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\Firewall\\ExceptionListener";

/// `class ExceptionListener`.
pub struct ExceptionListener {
    token_storage: Arc<dyn TokenStorageInterface>,
    authentication_trust_resolver: Arc<dyn AuthenticationTrustResolverInterface>,
    http_utils: Arc<HttpUtils>,
    firewall_name: String,
    authentication_entry_point: Option<Arc<dyn AuthenticationEntryPointInterface>>,
    error_page: Option<String>,
    access_denied_handler: Option<Arc<dyn AccessDeniedHandlerInterface>>,
    logger: Option<Arc<dyn LoggerInterface>>,
    stateless: bool,
    this: Weak<Self>,
}

/// `ExceptionListener`'s optional arguments, by name.
#[derive(Default)]
pub struct ExceptionListenerOptions {
    pub authentication_entry_point: Option<Arc<dyn AuthenticationEntryPointInterface>>,
    pub error_page: Option<String>,
    pub access_denied_handler: Option<Arc<dyn AccessDeniedHandlerInterface>>,
    pub logger: Option<Arc<dyn LoggerInterface>>,
    pub stateless: bool,
}

fn shared(e: &Error) -> Throwable {
    Arc::new(e.clone())
}

fn boxed(e: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(e)
}

fn exception_context(exception: Throwable) -> Vec<(String, ContextValue)> {
    vec![("exception".to_owned(), ContextValue::Exception(exception))]
}

/// `catch (\Exception $e)`: what is not an `\Exception` (an `\Error`)
/// goes on.
fn catch_exception(e: Throwable) -> Result<Throwable, Throwable> {
    if instance_of(&*e, "Exception") {
        Ok(e)
    } else {
        Err(e)
    }
}

/// The next throwable of `getPrevious()`'s chain.
fn previous(e: &(dyn std::error::Error + 'static)) -> Option<Throwable> {
    if let Some(error) = e.downcast_ref::<Error>() {
        return error.previous.as_deref().map(shared);
    }
    if let Some(error) = e.downcast_ref::<HttpException>() {
        return error.get_previous().cloned();
    }
    if let Some(error) = e.downcast_ref::<PhpException>() {
        return error.get_previous().cloned();
    }
    None
}

impl ExceptionListener {
    /// `new ExceptionListener($tokenStorage, $authenticationTrustResolver,
    /// $httpUtils, $firewallName, ...)`.
    pub fn new(
        token_storage: Arc<dyn TokenStorageInterface>,
        authentication_trust_resolver: Arc<dyn AuthenticationTrustResolverInterface>,
        http_utils: Arc<HttpUtils>,
        firewall_name: impl Into<String>,
        options: ExceptionListenerOptions,
    ) -> Arc<Self> {
        let firewall_name = firewall_name.into();
        Arc::new_cyclic(|this| Self {
            token_storage,
            authentication_trust_resolver,
            http_utils,
            firewall_name,
            authentication_entry_point: options.authentication_entry_point,
            error_page: options.error_page,
            access_denied_handler: options.access_denied_handler,
            logger: options.logger,
            stateless: options.stateless,
            this: this.clone(),
        })
    }

    /// `$this->onKernelException(...)` as the dispatcher holds it.
    fn listener(&self) -> Option<Listener> {
        let this = self.this.upgrade()?;
        let object: symfony_event_dispatcher::Object = this;
        Some(Listener::Closure(Closure::from_method(
            object,
            "onKernelException",
        )))
    }

    /// `onKernelException($event)`: handles security related exceptions,
    /// the first one of the thrown exception's chain.
    ///
    /// # Errors
    ///
    /// What reading the token or a sub-request throws outside the
    /// `try` blocks.
    pub fn on_kernel_exception(&self, event: &mut ExceptionEvent) -> Result<(), Throwable> {
        let mut exception = Some(Arc::clone(event.get_throwable()));
        while let Some(current) = exception {
            if let Some(error) = current.downcast_ref::<Error>() {
                if error.is_authentication_exception() {
                    self.handle_authentication_exception(event, &current, error);
                    return Ok(());
                }

                if matches!(error.class, Class::AccessDenied(_)) {
                    return self.handle_access_denied_exception(event, &current, error);
                }

                if let Some(response) = error.lazy_response_of() {
                    event.set_response(response.clone());
                    return Ok(());
                }

                if matches!(error.class, Class::Logout) {
                    self.handle_logout_exception(event, &current, error);
                    return Ok(());
                }
            }
            exception = previous(&*current);
        }

        Ok(())
    }

    fn handle_authentication_exception(
        &self,
        event: &mut ExceptionEvent,
        thrown: &Throwable,
        exception: &Error,
    ) {
        if let Some(logger) = &self.logger {
            logger.info(
                "An AuthenticationException was thrown; redirecting to authentication entry point.",
                exception_context(Arc::clone(thrown)),
            );
        }

        let request = event.get_request().clone();
        match self.start_authentication(&request, thrown, exception) {
            Ok(response) => {
                event.set_response(Handle::new(response));
                event.allow_custom_response_code();
            }
            Err(e) => match catch_exception(e) {
                Ok(e) | Err(e) => event.set_throwable(e),
            },
        }
    }

    fn handle_access_denied_exception(
        &self,
        event: &mut ExceptionEvent,
        thrown: &Throwable,
        exception: &Error,
    ) -> Result<(), Throwable> {
        event.set_throwable(
            HttpException::access_denied(HttpArgs {
                message: PhpString::from(exception.message.as_str()),
                previous: Some(Arc::clone(thrown)),
                ..HttpArgs::default()
            })
            .throwable(),
        );

        let token = self
            .token_storage
            .get_token()
            .map_err(|e| Arc::new(e) as Throwable)?;
        if !self
            .authentication_trust_resolver
            .is_full_fledged(token.as_deref())
        {
            if let Some(logger) = &self.logger {
                logger.debug(
                    "Access denied, the user is not fully authenticated; redirecting to authentication entry point.",
                    exception_context(Arc::clone(thrown)),
                );
            }

            let mut insufficient_authentication_exception = Error::new(
                Class::InsufficientAuthentication,
                "Full authentication is required to access this resource.",
            )
            .with_previous(exception.clone());
            if let Some(token) = token {
                insufficient_authentication_exception.set_token(token);
            }

            let request = event.get_request().clone();
            let insufficient = shared(&insufficient_authentication_exception);
            match self.start_authentication(
                &request,
                &insufficient,
                &insufficient_authentication_exception,
            ) {
                Ok(response) => event.set_response(Handle::new(response)),
                Err(e) => event.set_throwable(catch_exception(e)?),
            }

            return Ok(());
        }

        if let Some(logger) = &self.logger {
            logger.debug(
                "Access denied, the user is neither anonymous, nor remember-me.",
                exception_context(Arc::clone(thrown)),
            );
        }

        let handled = (|| -> Result<(), Throwable> {
            if let Some(handler) = &self.access_denied_handler {
                let response = handler.handle(event.get_request(), exception)?;

                if let Some(response) = response {
                    event.set_response(Handle::new(response));
                }
            } else if let Some(error_page) = &self.error_page {
                let request = event.get_request().clone();
                let mut sub_request = request.with_mut(|request| {
                    self.http_utils
                        .create_request(request, error_page.as_bytes())
                })?;
                sub_request.attributes_mut().set(
                    SecurityRequestAttributes::ACCESS_DENIED_ERROR,
                    ExceptionObject::value(exception.clone()),
                );

                let response = event.get_kernel().handle(
                    &Handle::new(sub_request),
                    <dyn HttpKernelInterface>::SUB_REQUEST,
                    true,
                )?;
                event.set_response(response);
                event.allow_custom_response_code();
            }
            Ok(())
        })();

        if let Err(e) = handled {
            let e = catch_exception(e)?;
            if let Some(logger) = &self.logger {
                logger.error(
                    "An exception was thrown when handling an AccessDeniedException.",
                    exception_context(Arc::clone(&e)),
                );
            }

            event.set_throwable(
                PhpException::new(
                    PhpClass::RuntimeException,
                    "Exception thrown when handling an exception.",
                )
                .with_previous(e)
                .throwable(),
            );
        }

        Ok(())
    }

    fn handle_logout_exception(
        &self,
        event: &mut ExceptionEvent,
        thrown: &Throwable,
        exception: &Error,
    ) {
        event.set_throwable(
            HttpException::access_denied(HttpArgs {
                message: PhpString::from(exception.message.as_str()),
                previous: Some(Arc::clone(thrown)),
                ..HttpArgs::default()
            })
            .throwable(),
        );

        if let Some(logger) = &self.logger {
            logger.info(
                "A LogoutException was thrown; wrapping with AccessDeniedHttpException",
                exception_context(Arc::clone(thrown)),
            );
        }
    }

    fn start_authentication(
        &self,
        request: &RequestHandle,
        thrown: &Throwable,
        auth_exception: &Error,
    ) -> Result<Response, Throwable> {
        let Some(entry_point) = &self.authentication_entry_point else {
            return Err(self.unauthorized_exception(thrown, auth_exception));
        };

        if let Some(logger) = &self.logger {
            logger.debug("Calling Authentication entry point.", Vec::new());
        }

        if !self.stateless {
            self.set_target_path(request)?;
        }

        if auth_exception.is_a("AccountStatusException") {
            // remove the security token to prevent infinite redirect loops
            self.token_storage
                .set_token(None)
                .map_err(|e| Arc::new(e) as Throwable)?;

            if let Some(logger) = &self.logger {
                logger.info(
                    "The security token was removed due to an AccountStatusException.",
                    exception_context(Arc::clone(thrown)),
                );
            }
        }

        match entry_point.start(request, Some(auth_exception)) {
            Err(e) if e.downcast_ref::<NotAnEntryPointException>().is_some() => {
                Err(self.unauthorized_exception(thrown, auth_exception))
            }
            other => other,
        }
    }

    /// `setTargetPath($request)`.
    fn set_target_path(&self, request: &RequestHandle) -> Result<(), Throwable> {
        // The session is used after the request is released: the first use
        // makes the session listener read the request.
        let target = request.with_mut(|request: &mut Request| -> Result<_, Throwable> {
            // session isn't required when using HTTP basic authentication mechanism for example
            if request.has_session(false)
                && request.is_method_safe().map_err(boxed)?
                && !request.is_xml_http_request()
                && request
                    .headers()
                    .get("Sec-Fetch-Mode", None)
                    .is_none_or(|mode| mode.as_bytes() != b"no-cors")
            {
                let session = request.get_session().map_err(boxed)?;
                let uri = request.get_uri().map_err(boxed)?;
                return Ok(Some((session, uri)));
            }
            Ok(None)
        })?;
        if let Some((session, uri)) = target {
            save_target_path(&*session, &self.firewall_name, uri).map_err(boxed)?;
        }
        Ok(())
    }

    /// `throwUnauthorizedException($authException)`.
    fn unauthorized_exception(&self, thrown: &Throwable, auth_exception: &Error) -> Throwable {
        if let Some(logger) = &self.logger {
            logger.notice(
                &format!(
                    "No Authentication entry point configured, returning a {} HTTP response. Configure \"entry_point\" on the firewall \"{}\" if you want to modify the response.",
                    401, self.firewall_name
                ),
                Vec::new(),
            );
        }

        HttpException::new(
            401,
            HttpArgs {
                message: PhpString::from(auth_exception.message.as_str()),
                previous: Some(Arc::clone(thrown)),
                code: auth_exception.code,
                headers: PhpArray::new(),
            },
        )
        .throwable()
    }
}

impl RegisteredListener for ExceptionListener {
    /// Registers a `onKernelException` listener to take care of security
    /// exceptions.
    fn register(&self, dispatcher: &dyn EventDispatcherInterface) -> Result<(), Throwable> {
        if let Some(listener) = self.listener() {
            dispatcher
                .add_listener(KernelEvents::EXCEPTION, listener, 1)
                .map_err(|e| Arc::new(e) as Throwable)?;
        }
        Ok(())
    }

    /// Unregisters the dispatcher.
    fn unregister(&self, dispatcher: &dyn EventDispatcherInterface) -> Result<(), Throwable> {
        if let Some(listener) = self.listener() {
            dispatcher
                .remove_listener(KernelEvents::EXCEPTION, &listener)
                .map_err(|e| Arc::new(e) as Throwable)?;
        }
        Ok(())
    }
}

impl Callable for ExceptionListener {
    fn class(&self) -> &'static str {
        EXCEPTION_LISTENER
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        match method {
            "onKernelException" => {
                let Some(event) = event.downcast_mut::<ExceptionEvent>() else {
                    return Err(Box::new(
                        PhpException::new(
                            PhpClass::TypeError,
                            format!(
                                "{EXCEPTION_LISTENER}::onKernelException(): Argument #1 ($event) must be of type {}",
                                ExceptionEvent::CLASS
                            ),
                        )
                        .throwable(),
                    ));
                };
                self.on_kernel_exception(event)
                    .map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
            }
            other => Err(UndefinedMethod::error(EXCEPTION_LISTENER, other)),
        }
    }
}
