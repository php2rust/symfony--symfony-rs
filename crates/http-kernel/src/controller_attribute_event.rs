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
//! event's. `evaluate()` is not ported (`ExpressionLanguage`).

use php_value::Value;
use symfony_event_dispatcher::EventObject;

use crate::controller::Controller;
use crate::event::{
    ControllerArgumentsEvent, ControllerEvent, ExceptionEvent, FinishRequestEvent, ResponseEvent,
    ViewEvent,
};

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
