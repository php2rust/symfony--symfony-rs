//! Port of Symfony\Component\HttpKernel\Event\ControllerAttributeEvent.php:
//! the event dispatched for each controller attribute.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Event/ControllerAttributeEvent.php
//!
//! `$kernelEvent` is the kernel event itself in PHP. Here the controller
//! events are shared handles, so the attribute event holds the same
//! event; another kernel event is moved in for the dispatch and back out
//! after it ([`crate::controller_attributes_listener`]), so that what a
//! listener changes (the response, the propagation) is the kernel
//! event's. The `ExpressionLanguage` is an [`ExpressionEvaluator`].

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_event_dispatcher::EventObject;
use symfony_http_foundation::request_stack::RequestHandle;

use crate::controller::Controller;
use crate::event::{
    ControllerArgumentsEvent, ControllerEvent, ControllerMetadata, ExceptionEvent,
    ExpressionEvaluator, FinishRequestEvent, ResponseEvent, ViewEvent,
};
use crate::exception::{PhpClass, PhpException, Throwable};

/// The kernel event an attribute event holds (`KernelEvent $kernelEvent`).
#[derive(Clone)]
pub enum AttributeKernelEvent {
    Controller(ControllerEvent),
    ControllerArguments(ControllerArgumentsEvent),
    View(ViewEvent),
    Response(ResponseEvent),
    Exception(ExceptionEvent),
    FinishRequest(FinishRequestEvent),
}

impl AttributeKernelEvent {
    /// `isPropagationStopped()` of the kernel event.
    pub fn is_propagation_stopped(&self) -> bool {
        match self {
            Self::Controller(e) => EventObject::is_propagation_stopped(e),
            Self::ControllerArguments(e) => EventObject::is_propagation_stopped(e),
            Self::View(e) => e.is_propagation_stopped(),
            Self::Response(e) => e.is_propagation_stopped(),
            Self::Exception(e) => e.is_propagation_stopped(),
            Self::FinishRequest(e) => e.is_propagation_stopped(),
        }
    }

    /// `getRequest()` of the kernel event.
    pub fn get_request(&self) -> RequestHandle {
        match self {
            Self::Controller(e) => e.get_request(),
            Self::ControllerArguments(e) => e.get_request(),
            Self::View(e) => e.get_request().clone(),
            Self::Response(e) => e.get_request().clone(),
            Self::Exception(e) => e.get_request().clone(),
            Self::FinishRequest(e) => e.get_request().clone(),
        }
    }

    /// The controller of a `ControllerEvent` or a
    /// `ControllerArgumentsEvent`.
    pub fn controller(&self) -> Option<Controller> {
        match self {
            Self::Controller(e) => Some(e.get_controller()),
            Self::ControllerArguments(e) => Some(e.get_controller()),
            _ => None,
        }
    }
}

/// `ControllerAttributeEvent`.
#[derive(Clone)]
pub struct ControllerAttributeEvent {
    /// `$attribute`.
    pub attribute: Value,
    /// `$kernelEvent`.
    pub kernel_event: AttributeKernelEvent,
    controller: Option<Controller>,
    expression_language: Option<Arc<dyn ExpressionEvaluator>>,
}

impl ControllerAttributeEvent {
    /// `ControllerAttributeEvent::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\Event\\ControllerAttributeEvent";

    /// `new ControllerAttributeEvent($attribute, $kernelEvent)`: the
    /// controller of a controller event is remembered.
    pub fn new(attribute: Value, kernel_event: AttributeKernelEvent) -> Self {
        let controller = kernel_event.controller();
        Self {
            attribute,
            kernel_event,
            controller,
            expression_language: None,
        }
    }

    /// `new ControllerAttributeEvent($attribute, $kernelEvent,
    /// $expressionLanguage)`.
    #[must_use]
    pub fn with_expression_language(
        mut self,
        expression_language: Arc<dyn ExpressionEvaluator>,
    ) -> Self {
        self.expression_language = Some(expression_language);
        self
    }

    /// `evaluate($value, $expressionLanguage)`: by the kernel event, or the
    /// controller metadata it carries; the event's `ExpressionLanguage`
    /// when none is given.
    pub fn evaluate(
        &self,
        value: &Value,
        expression_language: Option<&dyn ExpressionEvaluator>,
    ) -> Result<Value, Throwable> {
        if !crate::event::is_evaluable(value) {
            return Ok(value.clone());
        }

        let expression_language = expression_language.or(self.expression_language.as_deref());

        let metadata = match &self.kernel_event {
            AttributeKernelEvent::Controller(event) => {
                return event.evaluate(
                    value,
                    expression_language,
                    php2rs_compatibility_tools::value::PhpArray::new(),
                );
            }
            AttributeKernelEvent::ControllerArguments(event) => {
                return event.evaluate(value, expression_language);
            }
            AttributeKernelEvent::View(event) => event
                .controller_metadata
                .clone()
                .map(ControllerMetadata::Arguments),
            AttributeKernelEvent::Response(event) => event
                .controller_metadata
                .clone()
                .map(ControllerMetadata::Arguments),
            AttributeKernelEvent::Exception(event) => event.controller_metadata.clone(),
            AttributeKernelEvent::FinishRequest(event) => event.controller_metadata.clone(),
        };

        match metadata {
            Some(metadata) => metadata.evaluate(value, expression_language),
            None => Err(PhpException::new(
                PhpClass::UnhandledMatchError,
                "Unhandled match case true",
            )
            .throwable()),
        }
    }

    /// `isPropagationStopped()`: the kernel event's propagation is stopped,
    /// or its controller changed.
    pub fn is_propagation_stopped(&self) -> bool {
        if self.kernel_event.is_propagation_stopped() {
            return true;
        }

        let Some(controller) = &self.controller else {
            return false;
        };

        self.kernel_event
            .controller()
            .is_some_and(|current| !current.same(controller))
    }
}

impl EventObject for ControllerAttributeEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        Self::is_propagation_stopped(self)
    }
}
