//! `EventListener\PsrResponseListener`: converts a PSR-7 response that a
//! controller returned to an `HttpFoundation` response.
//!
//! A PSR-7 response is a controller result when it is a
//! [`ResponseObject`].
//!
//! Upstream: symfony/psr-http-message-bridge EventListener/PsrResponseListener.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_kernel::event::ViewEvent;
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::http_kernel::KernelEvents;

use crate::factory::HttpFoundationFactory;
use crate::http_foundation_factory_interface::HttpFoundationFactoryInterface;
use crate::message_object::ResponseObject;

/// `PsrResponseListener::class`.
pub const CLASS: &str = "Symfony\\Bridge\\PsrHttpMessage\\EventListener\\PsrResponseListener";

/// `PsrResponseListener`.
#[derive(Clone)]
pub struct PsrResponseListener {
    http_foundation_factory: Arc<dyn HttpFoundationFactoryInterface + Send + Sync>,
}

impl Default for PsrResponseListener {
    fn default() -> Self {
        Self::new(None)
    }
}

impl PsrResponseListener {
    /// `new PsrResponseListener($httpFoundationFactory)`.
    pub fn new(
        http_foundation_factory: Option<Arc<dyn HttpFoundationFactoryInterface + Send + Sync>>,
    ) -> Self {
        Self {
            http_foundation_factory: http_foundation_factory
                .unwrap_or_else(|| Arc::new(HttpFoundationFactory::default())),
        }
    }

    /// `onKernelView($event)`: do the conversion if applicable and update
    /// the response of the event.
    ///
    /// # Errors
    ///
    /// What building the `HttpFoundation` response throws.
    pub fn on_kernel_view(&self, event: &mut ViewEvent) -> Result<(), Throwable> {
        let Value::Object(object) = event.get_controller_result() else {
            return Ok(());
        };
        let Some(controller_result) = object.downcast_ref::<ResponseObject>() else {
            return Ok(());
        };

        let response = self
            .http_foundation_factory
            .create_response(controller_result.response(), false)
            .map_err(|e| Arc::new(e) as Throwable)?;
        event.set_response(Handle::new(response));
        Ok(())
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(KernelEvents::VIEW, Subscription::Method("onKernelView"))]
    }
}

impl Callable for PsrResponseListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        match method {
            "onKernelView" => {
                let Some(event) = event.downcast_mut::<ViewEvent>() else {
                    return Err(Box::new(
                        PhpException::new(
                            PhpClass::TypeError,
                            format!(
                                "{CLASS}::onKernelView(): Argument #1 ($event) must be of type {}",
                                ViewEvent::CLASS
                            ),
                        )
                        .throwable(),
                    ));
                };
                self.on_kernel_view(event)
                    .map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for PsrResponseListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
