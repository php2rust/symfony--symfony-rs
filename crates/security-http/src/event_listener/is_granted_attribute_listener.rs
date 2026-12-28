//! Port of Symfony\Component\Security\Http\EventListener\IsGrantedAttributeListener.php:
//! handles the `#[IsGranted]` attribute on controllers.
//!
//! A subject that is an `Expression` or a `\Closure` object is evaluated
//! by the kernel event, with the listener's expression language
//! ([`IsGrantedAttributeListener::with_expression_language`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EventListener/IsGrantedAttributeListener.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_expression_language::Expression;
use symfony_http_foundation::request::Request;
use symfony_http_kernel::controller_attribute_event::{
    AttributeKernelEvent, ControllerAttributeEvent,
};
use symfony_http_kernel::controller_attributes_listener;
use symfony_http_kernel::event::{ControllerArgumentsEvent, ExpressionEvaluator};
use symfony_http_kernel::exception::{HttpArgs, HttpException, PhpClass, PhpException, Throwable};
use symfony_http_kernel::http_kernel::KernelEvents;
use symfony_http_kernel::map_payload_attribute::MapPayloadAttribute;
use symfony_security_core::Error;
use symfony_security_core::authorization::{AccessDecision, AuthorizationCheckerInterface};
use symfony_security_core::exception::Class;

use crate::attribute::is_granted::{IS_GRANTED, IsGranted};

/// `IsGrantedAttributeListener::class`.
pub const IS_GRANTED_ATTRIBUTE_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\IsGrantedAttributeListener";

/// `KernelEvents::CONTROLLER_ARGUMENTS.'.'.IsGranted::class`: the event
/// the listener subscribes to.
pub const CONTROLLER_ARGUMENTS_IS_GRANTED: &str =
    "kernel.controller_arguments.Symfony\\Component\\Security\\Http\\Attribute\\IsGranted";

/// `$mapRequestPayload`: maps the arguments of the event that
/// `#[MapRequestPayload]`, `#[MapQueryString]` or `#[MapUploadedFile]` did
/// not map yet.
pub type MapRequestPayload =
    Arc<dyn Fn(&ControllerArgumentsEvent) -> Result<(), Throwable> + Send + Sync>;

/// `IsGrantedAttributeListener`.
pub struct IsGrantedAttributeListener {
    auth_checker: Arc<dyn AuthorizationCheckerInterface>,
    expression_language: Option<Arc<dyn ExpressionEvaluator>>,
    map_request_payload: Option<MapRequestPayload>,
}

impl IsGrantedAttributeListener {
    /// `new IsGrantedAttributeListener($authChecker)`.
    pub fn new(auth_checker: Arc<dyn AuthorizationCheckerInterface>) -> Self {
        Self {
            auth_checker,
            expression_language: None,
            map_request_payload: None,
        }
    }

    /// `new IsGrantedAttributeListener($authChecker, $expressionLanguage)`.
    #[must_use]
    pub fn with_expression_language(
        mut self,
        expression_language: Arc<dyn ExpressionEvaluator>,
    ) -> Self {
        self.expression_language = Some(expression_language);
        self
    }

    /// `new IsGrantedAttributeListener($authChecker, $expressionLanguage,
    /// $mapRequestPayload)`.
    #[must_use]
    pub fn with_map_request_payload(mut self, map_request_payload: MapRequestPayload) -> Self {
        self.map_request_payload = Some(map_request_payload);
        self
    }

    /// `onKernelControllerAttribute($event)`: only a
    /// `ControllerArgumentsEvent` is checked.
    ///
    /// # Errors
    ///
    /// `AccessDeniedException`, `HttpException` or `RuntimeException` (a
    /// missing subject), as [`Self::on_kernel_controller_arguments`].
    pub fn on_kernel_controller_attribute(
        &self,
        event: &ControllerAttributeEvent,
    ) -> Result<(), Throwable> {
        let AttributeKernelEvent::ControllerArguments(kernel_event) = &event.kernel_event else {
            return Ok(());
        };

        self.process_attribute(&event.attribute, kernel_event)
    }

    /// `onKernelControllerArguments($event)` (internal since Symfony 8.1):
    /// checks every `IsGranted` attribute of the controller.
    ///
    /// # Errors
    ///
    /// `AccessDeniedException` (a security-core [`Error`]) when access is
    /// denied, an `HttpException` when the attribute has a status code,
    /// `RuntimeException` when a subject names no argument.
    pub fn on_kernel_controller_arguments(
        &self,
        event: &ControllerArgumentsEvent,
    ) -> Result<(), Throwable> {
        let grouped = event.get_attributes(None);
        for (_, attributes) in grouped.iter() {
            let Value::Array(attributes) = attributes else {
                continue;
            };
            let is_granted = attributes.iter().next().is_some_and(|(_, attribute)| {
                attribute
                    .as_object()
                    .is_some_and(|object| object.instance_of(IS_GRANTED))
            });
            if !is_granted {
                continue;
            }
            for (_, attribute) in attributes.iter() {
                self.process_attribute(attribute, event)?;
            }
        }

        Ok(())
    }

    fn process_attribute(
        &self,
        attribute: &Value,
        event: &ControllerArgumentsEvent,
    ) -> Result<(), Throwable> {
        let Some(attribute) = IsGranted::of(attribute) else {
            return Err(not_ported(
                "an IsGranted attribute that is not an IsGranted object",
            ));
        };

        if !attribute.methods.is_empty() {
            let method = event
                .get_request()
                .with_mut(Request::get_method)
                .map_err(|e| Arc::new(e) as Throwable)?;
            let method = String::from_utf8_lossy(method.as_bytes()).into_owned();
            if !attribute.methods.contains(&method) {
                return Ok(());
            }
        }

        if let Some(map_request_payload) = &self.map_request_payload
            && match &attribute.subject {
                Value::Array(references) => references
                    .values()
                    .any(|reference| self.reads_unmapped_arguments(reference, event)),
                reference if reference.is_truthy() => {
                    self.reads_unmapped_arguments(reference, event)
                }
                _ => false,
            }
        {
            map_request_payload(event)?;
        }

        let subject = match &attribute.subject {
            Value::Null => Value::Null,
            Value::Array(references) if !references.is_empty() => {
                let mut subject = PhpArray::new();
                for (key, reference) in references.iter() {
                    let key = match key {
                        Key::Str(_) => key.clone(),
                        Key::Int(_) => Key::from_bytes(string_of(reference)?.as_bytes()),
                    };
                    subject.insert(key, self.get_is_granted_subject(reference, event)?);
                }
                Value::Array(subject)
            }
            reference if reference.is_truthy() => self.get_is_granted_subject(reference, event)?,
            _ => Value::Null,
        };
        let mut access_decision = AccessDecision::default();

        access_decision.is_granted = self
            .auth_checker
            .is_granted(&attribute.attribute, &subject, Some(&mut access_decision))
            .map_err(|e| Arc::new(e) as Throwable)?;
        if access_decision.is_granted {
            return Ok(());
        }

        let message = match attribute.message.as_deref() {
            Some(message) if !message.is_empty() && message != "0" => message.to_owned(),
            _ => access_decision.get_message(),
        };

        if let Some(status_code) = attribute.status_code.filter(|code| *code != 0) {
            let args = HttpArgs {
                code: attribute.exception_code.unwrap_or(0),
                ..HttpArgs::message(message)
            };
            return Err(HttpException::from_status_code(status_code, args).throwable());
        }

        let mut e =
            Error::access_denied(message).with_code(attribute.exception_code.unwrap_or(403));
        if let Class::AccessDenied(denied) = &mut e.class {
            denied.attributes = vec![attribute.attribute.clone()];
            denied.subject = subject;
            denied.access_decision = Some(access_decision);
        }

        Err(Arc::new(e))
    }

    /// `getSubscribedEvents()`: the `IsGranted` attribute event of
    /// `kernel.controller_arguments`, or that event itself without a
    /// `ControllerAttributesListener` to dispatch the attribute's own.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        if !controller_attributes_listener::is_loaded() {
            return vec![(
                KernelEvents::CONTROLLER_ARGUMENTS,
                Subscription::Prioritized("onKernelControllerArguments", 20),
            )];
        }

        vec![(
            CONTROLLER_ARGUMENTS_IS_GRANTED,
            Subscription::Method("onKernelControllerAttribute"),
        )]
    }

    /// Whether the subject reads an argument that `#[MapRequestPayload]`,
    /// `#[MapQueryString]` or `#[MapUploadedFile]` did not map yet.
    fn reads_unmapped_arguments(
        &self,
        reference: &Value,
        event: &ControllerArgumentsEvent,
    ) -> bool {
        if !is_closure_or_expression(reference) {
            let Some(name) = reference.to_php_string() else {
                return false;
            };
            return match event
                .get_named_arguments()
                .get(&Key::from_bytes(name.as_bytes()))
            {
                Some(Value::Array(argument)) => argument.values().any(is_unmapped),
                Some(argument) => is_unmapped(argument),
                None => false,
            };
        }

        if !event.get_arguments().iter().any(is_unmapped) {
            return false;
        }

        let Some(expression) = Expression::of(reference) else {
            return true;
        };

        self.expression_language
            .as_ref()
            .is_some_and(|language| !language.reads_only(expression, &["request", "this"]))
    }

    fn get_is_granted_subject(
        &self,
        reference: &Value,
        event: &ControllerArgumentsEvent,
    ) -> Result<Value, Throwable> {
        if is_closure_or_expression(reference) {
            return event.evaluate(reference, self.expression_language.as_deref());
        }

        let name = subject_name(reference)?;
        let arguments = event.get_named_arguments();

        arguments.get(&Key::from(name.as_str())).cloned().ok_or_else(|| {
            Arc::new(Error::new(
                Class::Runtime,
                format!(
                    "Could not find the subject \"{name}\" for the #[IsGranted] attribute. Try adding a \"${name}\" argument to your controller method."
                ),
            )) as Throwable
        })
    }
}

/// `isUnmapped($argument)`.
fn is_unmapped(argument: &Value) -> bool {
    MapPayloadAttribute::of(argument).is_some()
}

/// `$subjectRef instanceof \Closure || $subjectRef instanceof
/// Expression`.
fn is_closure_or_expression(reference: &Value) -> bool {
    reference.as_object().is_some_and(|object| {
        object.class() == php2rs_compatibility_tools::value::object::Closure::CLASS
            || object.instance_of("Symfony\\Component\\ExpressionLanguage\\Expression")
            || object.class() == "Symfony\\Component\\ExpressionLanguage\\Expression"
    })
}

/// A subject reference: the name of a controller argument.
fn subject_name(reference: &Value) -> Result<String, Throwable> {
    string_of(reference).map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
}

/// `(string) $ref`.
fn string_of(reference: &Value) -> Result<php2rs_compatibility_tools::value::PhpString, Throwable> {
    reference.to_php_string().ok_or_else(|| {
        PhpException::new(
            PhpClass::Error,
            format!(
                "Object of class {} could not be converted to string",
                reference.debug_type()
            ),
        )
        .throwable()
    })
}

fn not_ported(what: &str) -> Throwable {
    PhpException::new(
        PhpClass::LogicException,
        format!("{what} is not ported yet"),
    )
    .throwable()
}

impl Callable for IsGrantedAttributeListener {
    fn class(&self) -> &'static str {
        IS_GRANTED_ATTRIBUTE_LISTENER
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
            other => return Err(UndefinedMethod::error(IS_GRANTED_ATTRIBUTE_LISTENER, other)),
        };
        result.map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
    }
}

fn type_error(method: &str, class: &str) -> Throwable {
    PhpException::new(
        PhpClass::TypeError,
        format!(
            "{IS_GRANTED_ATTRIBUTE_LISTENER}::{method}(): Argument #1 ($event) must be of type {class}"
        ),
    )
    .throwable()
}

impl EventSubscriber for IsGrantedAttributeListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
