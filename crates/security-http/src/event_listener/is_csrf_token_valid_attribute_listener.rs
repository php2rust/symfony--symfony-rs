//! Port of Symfony\Component\Security\Http\EventListener\IsCsrfTokenValidAttributeListener.php:
//! handles the `#[IsCsrfTokenValid]` attribute on controllers.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EventListener/IsCsrfTokenValidAttributeListener.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_foundation::request::Request;
use symfony_http_kernel::controller_attribute_event::{
    AttributeKernelEvent, ControllerAttributeEvent,
};
use symfony_http_kernel::controller_attributes_listener;
use symfony_http_kernel::event::{ControllerArgumentsEvent, ExpressionEvaluator};
use symfony_http_kernel::exception::{HttpArgs, PhpClass, PhpException, Throwable};
use symfony_http_kernel::http_kernel::KernelEvents;
use symfony_http_kernel::recoverable_attribute::declare_recoverable;
use symfony_security_csrf::csrf_token::CsrfToken;
use symfony_security_csrf::csrf_token_manager_interface::CsrfTokenManagerInterface;

use crate::attribute::is_csrf_token_valid::{IS_CSRF_TOKEN_VALID, IsCsrfTokenValid};
use crate::exception::{INVALID_CSRF_TOKEN_EXCEPTION, invalid_csrf_token};

/// `IsCsrfTokenValidAttributeListener::class`.
pub const IS_CSRF_TOKEN_VALID_ATTRIBUTE_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\IsCsrfTokenValidAttributeListener";

/// `KernelEvents::CONTROLLER_ARGUMENTS.'.'.IsCsrfTokenValid::class`: the
/// event the listener subscribes to.
pub const CONTROLLER_ARGUMENTS_IS_CSRF_TOKEN_VALID: &str =
    "kernel.controller_arguments.Symfony\\Component\\Security\\Http\\Attribute\\IsCsrfTokenValid";

/// `final class IsCsrfTokenValidAttributeListener`.
pub struct IsCsrfTokenValidAttributeListener {
    csrf_token_manager: Arc<dyn CsrfTokenManagerInterface>,
    expression_language: Option<Arc<dyn ExpressionEvaluator>>,
}

fn http(e: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(e)
}

impl IsCsrfTokenValidAttributeListener {
    /// `new IsCsrfTokenValidAttributeListener($csrfTokenManager,
    /// $expressionLanguage)`.
    pub fn new(
        csrf_token_manager: Arc<dyn CsrfTokenManagerInterface>,
        expression_language: Option<Arc<dyn ExpressionEvaluator>>,
    ) -> Self {
        declare_recoverable(IS_CSRF_TOKEN_VALID, &[INVALID_CSRF_TOKEN_EXCEPTION]);
        Self {
            csrf_token_manager,
            expression_language,
        }
    }

    /// `onKernelControllerAttribute($event)`: only a
    /// `ControllerArgumentsEvent` is checked.
    ///
    /// # Errors
    ///
    /// As [`Self::on_kernel_controller_arguments`].
    pub fn on_kernel_controller_attribute(
        &self,
        event: &ControllerAttributeEvent,
    ) -> Result<(), Throwable> {
        let AttributeKernelEvent::ControllerArguments(kernel_event) = &event.kernel_event else {
            return Ok(());
        };

        self.process_attribute(&event.attribute, kernel_event)
    }

    /// `onKernelControllerArguments($event)`: checks every
    /// `IsCsrfTokenValid` attribute of the controller.
    ///
    /// # Errors
    ///
    /// [`invalid_csrf_token`] for a missing or invalid token, a `TypeError` for an id that is not a
    /// string, and what evaluating the id throws.
    pub fn on_kernel_controller_arguments(
        &self,
        event: &ControllerArgumentsEvent,
    ) -> Result<(), Throwable> {
        let attributes = event.get_attributes(Some(IS_CSRF_TOKEN_VALID));
        for (_, attribute) in attributes.iter() {
            self.process_attribute(attribute, event)?;
        }

        Ok(())
    }

    fn process_attribute(
        &self,
        attribute: &Value,
        event: &ControllerArgumentsEvent,
    ) -> Result<(), Throwable> {
        let Some(attribute) = IsCsrfTokenValid::of(attribute) else {
            return Err(PhpException::new(
                PhpClass::TypeError,
                format!("The attribute must be an instance of {IS_CSRF_TOKEN_VALID}"),
            )
            .throwable());
        };
        let request = event.get_request();

        let id = event.evaluate(&attribute.id, self.expression_language.as_deref())?;
        let Value::String(id) = id else {
            return Err(PhpException::new(
                PhpClass::TypeError,
                format!(
                    "The value of the \"$id\" option of the \"{IS_CSRF_TOKEN_VALID}\" attribute must evaluate to a string, \"{}\" given.",
                    id.debug_type()
                ),
            )
            .throwable());
        };

        if !attribute.methods.is_empty() {
            let method = request.with_mut(Request::get_method).map_err(http)?;
            let method = String::from_utf8_lossy(method.as_bytes()).into_owned();
            if !attribute.methods.contains(&method) {
                return Ok(());
            }
        }

        let token_value = request
            .with_mut(|r| Self::get_token_value(r, attribute.token_source, &attribute.token_key))?;
        let valid = match token_value {
            None => false,
            Some(token_value) => self
                .csrf_token_manager
                .is_token_valid(&CsrfToken::new(
                    id.to_string_lossy().into_owned(),
                    Some(&token_value),
                ))
                .map_err(|e| -> Throwable { Arc::new(e) })?,
        };
        if !valid {
            return Err(invalid_csrf_token(HttpArgs::default()).throwable());
        }

        Ok(())
    }

    /// `getSubscribedEvents()`: without a `ControllerAttributesListener`,
    /// which dispatches the attribute's own event, all the attributes at
    /// once.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        if !controller_attributes_listener::is_loaded() {
            return vec![(
                KernelEvents::CONTROLLER_ARGUMENTS,
                Subscription::Prioritized("onKernelControllerArguments", 25),
            )];
        }

        vec![(
            CONTROLLER_ARGUMENTS_IS_CSRF_TOKEN_VALID,
            Subscription::Method("onKernelControllerAttribute"),
        )]
    }

    /// `getTokenValue($request, $tokenSource, $tokenKey)`: the first
    /// source of the mask, in the order payload, query, header, that has
    /// the key.
    fn get_token_value(
        request: &mut Request,
        token_source: i64,
        token_key: &str,
    ) -> Result<Option<String>, Throwable> {
        let to_string = |value: Value| -> Result<Option<String>, Throwable> {
            Ok(match value {
                Value::Null => None,
                other => Some(
                    other
                        .to_php_string()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                ),
            })
        };

        if token_source & IsCsrfTokenValid::SOURCE_PAYLOAD != 0 {
            let value = request
                .get_payload()
                .map_err(http)?
                .get(token_key, Value::Null)
                .map_err(http)?;
            if let Some(token) = to_string(value)? {
                return Ok(Some(token));
            }
        }
        if token_source & IsCsrfTokenValid::SOURCE_QUERY != 0 {
            let value = request.query().get(token_key, Value::Null).map_err(http)?;
            if let Some(token) = to_string(value)? {
                return Ok(Some(token));
            }
        }
        if token_source & IsCsrfTokenValid::SOURCE_HEADER != 0
            && let Some(token) = request.headers().get(token_key, None)
        {
            return Ok(Some(token.to_string_lossy().into_owned()));
        }

        Ok(None)
    }
}

impl Callable for IsCsrfTokenValidAttributeListener {
    fn class(&self) -> &'static str {
        IS_CSRF_TOKEN_VALID_ATTRIBUTE_LISTENER
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        let result = match method {
            "onKernelControllerAttribute" => match event.downcast_ref::<ControllerAttributeEvent>()
            {
                Some(event) => self.on_kernel_controller_attribute(event),
                None => Err(type_error(method, ControllerAttributeEvent::CLASS)),
            },
            "onKernelControllerArguments" => match event.downcast_ref::<ControllerArgumentsEvent>()
            {
                Some(event) => self.on_kernel_controller_arguments(event),
                None => Err(type_error(method, ControllerArgumentsEvent::CLASS)),
            },
            other => {
                return Err(UndefinedMethod::error(
                    IS_CSRF_TOKEN_VALID_ATTRIBUTE_LISTENER,
                    other,
                ));
            }
        };
        result.map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
    }
}

fn type_error(method: &str, class: &str) -> Throwable {
    PhpException::new(
        PhpClass::TypeError,
        format!(
            "{IS_CSRF_TOKEN_VALID_ATTRIBUTE_LISTENER}::{method}(): Argument #1 ($event) must be of type {class}"
        ),
    )
    .throwable()
}

impl EventSubscriber for IsCsrfTokenValidAttributeListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
