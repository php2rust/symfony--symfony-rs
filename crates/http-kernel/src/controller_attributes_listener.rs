//! Port of Symfony\Component\HttpKernel\EventListener\ControllerAttributesListener.php:
//! dispatches an event for each controller attribute that has listeners,
//! named `<kernel event>.<attribute class>`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel EventListener/ControllerAttributesListener.php
//!
//! An attribute's class hierarchy (`[$class => $class] + class_parents() +
//! class_implements()`) is its own class, then the configured classes it
//! is an instance of, in the configuration's order: PHP lists parents
//! before interfaces, which only matters for an attribute matching
//! several configured classes. The `ExpressionLanguage` argument is not
//! ported (`evaluate()` is not).

use std::sync::atomic::{AtomicBool, Ordering};

use php_value::{PhpArray, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};

use crate::controller_attribute_event::{AttributeKernelEvent, ControllerAttributeEvent};
use crate::event::{
    ControllerArgumentsEvent, ControllerEvent, ExceptionEvent, FinishRequestEvent, ResponseEvent,
    ViewEvent,
};
use crate::exception::{PhpClass, PhpException, Throwable};
use crate::http_kernel::KernelEvents;

/// `Symfony\Component\HttpKernel\EventListener\ControllerAttributesListener`.
pub const CLASS: &str =
    "Symfony\\Component\\HttpKernel\\EventListener\\ControllerAttributesListener";

/// `array<string, array<class-string, true>> $attributesWithListenersByEvent`.
pub type AttributesByEvent = Vec<(String, Vec<String>)>;

/// The event `beforeController()` takes: `ControllerEvent|ControllerArgumentsEvent`.
#[derive(Clone)]
pub enum BeforeControllerEvent {
    Controller(ControllerEvent),
    ControllerArguments(ControllerArgumentsEvent),
}

impl BeforeControllerEvent {
    fn kernel_event(&self) -> AttributeKernelEvent {
        match self {
            Self::Controller(e) => AttributeKernelEvent::Controller(e.clone()),
            Self::ControllerArguments(e) => AttributeKernelEvent::ControllerArguments(e.clone()),
        }
    }

    fn get_controller(&self) -> crate::controller::Controller {
        match self {
            Self::Controller(e) => e.get_controller(),
            Self::ControllerArguments(e) => e.get_controller(),
        }
    }

    fn get_attributes(&self) -> PhpArray {
        match self {
            Self::Controller(e) => e.get_attributes(Some("*")),
            Self::ControllerArguments(e) => e.get_attributes(Some("*")),
        }
    }

    fn is_propagation_stopped(&self) -> bool {
        match self {
            Self::Controller(e) => EventObject::is_propagation_stopped(e),
            Self::ControllerArguments(e) => EventObject::is_propagation_stopped(e),
        }
    }
}

/// A kernel event `afterController()` takes: one with controller
/// metadata.
pub trait AfterControllerEvent: Clone {
    /// `$event->controllerMetadata?->getAttributes('*') ?? []`.
    fn controller_attributes(&self) -> PhpArray;

    /// The event in an attribute event.
    fn into_kernel_event(self) -> AttributeKernelEvent;

    /// The event back from an attribute event.
    fn from_kernel_event(event: AttributeKernelEvent) -> Option<Self>;

    /// `isPropagationStopped()`.
    fn propagation_stopped(&self) -> bool;
}

macro_rules! after_controller_event {
    ($type:ty, $variant:ident) => {
        impl AfterControllerEvent for $type {
            fn controller_attributes(&self) -> PhpArray {
                self.controller_metadata
                    .as_ref()
                    .map_or_else(PhpArray::new, |m| m.get_attributes(Some("*")))
            }

            fn into_kernel_event(self) -> AttributeKernelEvent {
                AttributeKernelEvent::$variant(self)
            }

            fn from_kernel_event(event: AttributeKernelEvent) -> Option<Self> {
                match event {
                    AttributeKernelEvent::$variant(e) => Some(e),
                    _ => None,
                }
            }

            fn propagation_stopped(&self) -> bool {
                self.is_propagation_stopped()
            }
        }
    };
}

after_controller_event!(ViewEvent, View);
after_controller_event!(ResponseEvent, Response);
after_controller_event!(ExceptionEvent, Exception);
after_controller_event!(FinishRequestEvent, FinishRequest);

/// `ControllerAttributesListener`.
#[derive(Debug, Clone)]
pub struct ControllerAttributesListener {
    attributes_with_listeners_by_event: AttributesByEvent,
}

fn boxed(e: Throwable) -> symfony_event_dispatcher::Throwable {
    Box::new(e)
}

/// Whether a `ControllerAttributesListener` was made: what
/// `class_exists(ControllerAttributesListener::class, false)` (is the class
/// loaded?) tells `CacheAttributeListener::getSubscribedEvents()`.
static LOADED: AtomicBool = AtomicBool::new(false);

/// `class_exists(ControllerAttributesListener::class, false)`.
pub fn is_loaded() -> bool {
    LOADED.load(Ordering::Relaxed)
}

impl Default for ControllerAttributesListener {
    fn default() -> Self {
        Self::new(AttributesByEvent::new())
    }
}

impl ControllerAttributesListener {
    /// `new ControllerAttributesListener($attributesWithListenersByEvent)`.
    pub fn new(attributes_with_listeners_by_event: AttributesByEvent) -> Self {
        LOADED.store(true, Ordering::Relaxed);
        Self {
            attributes_with_listeners_by_event,
        }
    }

    /// `beforeController($event, $eventName, $dispatcher)`: the event of
    /// each attribute, in order; the attributes are read again when a
    /// listener changes the controller.
    ///
    /// # Errors
    ///
    /// What a listener throws, or `\LogicException` when listeners keep
    /// changing the controller.
    pub fn before_controller(
        &self,
        event: &BeforeControllerEvent,
        event_name: &str,
        dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        let mut controller = event.get_controller();
        let mut attributes = event.get_attributes();
        let mut swap_budget = i64::try_from(attributes.len()).unwrap_or(i64::MAX) << 3;

        'dispatch_attributes: loop {
            let list: Vec<Value> = attributes.iter().map(|(_, a)| a.clone()).collect();
            for attribute in &list {
                let attribute_event_names = self.get_attribute_event_names(attribute, event_name);
                if attribute_event_names.is_empty() {
                    continue;
                }

                for attribute_event_name in &attribute_event_names {
                    let mut attribute_event =
                        ControllerAttributeEvent::new(attribute.clone(), event.kernel_event());
                    dispatcher.dispatch(&mut attribute_event, Some(attribute_event_name))?;

                    if event.is_propagation_stopped() {
                        return Ok(());
                    }
                }

                let c = event.get_controller();
                if !c.same(&controller) {
                    swap_budget -= 1;
                    if swap_budget < 0 {
                        return Err(boxed(
                            PhpException::new(
                                PhpClass::LogicException,
                                format!(
                                    "Controller swap loop detected while dispatching attributes for event \"{event_name}\"; a listener keeps changing the controller."
                                ),
                            )
                            .throwable(),
                        ));
                    }
                    controller = c;
                    attributes = event.get_attributes();
                    continue 'dispatch_attributes;
                }
            }
            return Ok(());
        }
    }

    /// `afterController($event, $eventName, $dispatcher)`: the event of
    /// each attribute of the controller metadata, in reverse order.
    ///
    /// # Errors
    ///
    /// What a listener throws.
    pub fn after_controller<E: AfterControllerEvent>(
        &self,
        event: &mut E,
        event_name: &str,
        dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        let attributes: Vec<Value> = event
            .controller_attributes()
            .iter()
            .map(|(_, a)| a.clone())
            .collect();

        for attribute in attributes.iter().rev() {
            let attribute_event_names = self.get_attribute_event_names(attribute, event_name);

            for attribute_event_name in attribute_event_names.iter().rev() {
                let mut attribute_event = ControllerAttributeEvent::new(
                    attribute.clone(),
                    event.clone().into_kernel_event(),
                );
                let result = dispatcher.dispatch(&mut attribute_event, Some(attribute_event_name));
                if let Some(changed) = E::from_kernel_event(attribute_event.kernel_event) {
                    *event = changed;
                }
                result?;

                if event.propagation_stopped() {
                    return Ok(());
                }
            }
        }
        Ok(())
    }

    fn get_attribute_event_names(&self, attribute: &Value, event_name: &str) -> Vec<String> {
        let Some((_, attributes_with_listeners)) = self
            .attributes_with_listeners_by_event
            .iter()
            .find(|(name, _)| name == event_name)
        else {
            return Vec::new();
        };
        let Some(object) = attribute.as_object() else {
            return Vec::new();
        };

        let own = object.class().trim_start_matches('\\').to_owned();
        let mut hierarchy = vec![own.clone()];
        for class in attributes_with_listeners {
            if *class != own && object.instance_of(class) && !hierarchy.contains(class) {
                hierarchy.push(class.clone());
            }
        }

        hierarchy
            .into_iter()
            .filter(|class| attributes_with_listeners.contains(class))
            .map(|class| format!("{event_name}.{class}"))
            .collect()
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![
            (
                KernelEvents::CONTROLLER,
                Subscription::Prioritized("beforeController", -10000),
            ),
            (
                KernelEvents::CONTROLLER_ARGUMENTS,
                Subscription::Prioritized("beforeController", -10000),
            ),
            (
                KernelEvents::VIEW,
                Subscription::Prioritized("afterController", 10000),
            ),
            (
                KernelEvents::RESPONSE,
                Subscription::Prioritized("afterController", 10000),
            ),
            (
                KernelEvents::EXCEPTION,
                Subscription::Prioritized("afterController", 10000),
            ),
            (
                KernelEvents::FINISH_REQUEST,
                Subscription::Prioritized("afterController", 10000),
            ),
        ]
    }
}

fn type_error(method: &str, class: &str) -> symfony_event_dispatcher::Throwable {
    boxed(
        PhpException::new(
            PhpClass::TypeError,
            format!("{CLASS}::{method}(): Argument #1 ($event) must be of type {class}"),
        )
        .throwable(),
    )
}

impl Callable for ControllerAttributesListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        event_name: &str,
        dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        match method {
            "beforeController" => {
                let before = if let Some(e) = event.downcast_ref::<ControllerEvent>() {
                    BeforeControllerEvent::Controller(e.clone())
                } else if let Some(e) = event.downcast_ref::<ControllerArgumentsEvent>() {
                    BeforeControllerEvent::ControllerArguments(e.clone())
                } else {
                    return Err(type_error(
                        method,
                        "Symfony\\Component\\HttpKernel\\Event\\ControllerEvent|Symfony\\Component\\HttpKernel\\Event\\ControllerArgumentsEvent",
                    ));
                };
                self.before_controller(&before, event_name, dispatcher)
            }
            "afterController" => {
                if let Some(e) = event.downcast_mut::<ResponseEvent>() {
                    return self.after_controller(e, event_name, dispatcher);
                }
                if let Some(e) = event.downcast_mut::<ViewEvent>() {
                    return self.after_controller(e, event_name, dispatcher);
                }
                if let Some(e) = event.downcast_mut::<ExceptionEvent>() {
                    return self.after_controller(e, event_name, dispatcher);
                }
                if let Some(e) = event.downcast_mut::<FinishRequestEvent>() {
                    return self.after_controller(e, event_name, dispatcher);
                }
                // A kernel event without controller metadata: nothing to do.
                Ok(())
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for ControllerAttributesListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
