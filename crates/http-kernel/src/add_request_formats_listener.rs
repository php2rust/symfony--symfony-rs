//! Port of Symfony\Component\HttpKernel\EventListener\AddRequestFormatsListener.php:
//! adds configured formats to each request.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel EventListener/AddRequestFormatsListener.php

use php2rs_compatibility_tools::value::PhpString;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};

use crate::event::RequestEvent;
use crate::exception::{PhpClass, PhpException};
use crate::http_kernel::KernelEvents;

/// `Symfony\Component\HttpKernel\EventListener\AddRequestFormatsListener`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\EventListener\\AddRequestFormatsListener";

/// `AddRequestFormatsListener`.
#[derive(Debug, Clone, Default)]
pub struct AddRequestFormatsListener {
    formats: Vec<(PhpString, Vec<PhpString>)>,
}

impl AddRequestFormatsListener {
    /// `new AddRequestFormatsListener($formats)`: format => MIME types.
    pub fn new(formats: Vec<(PhpString, Vec<PhpString>)>) -> Self {
        Self { formats }
    }

    /// `onKernelRequest($event)`: adds request formats.
    pub fn on_kernel_request(&self, event: &RequestEvent) {
        event.get_request().with(|request| {
            for (format, mime_types) in &self.formats {
                request.set_format(format.clone(), mime_types.iter().cloned());
            }
        });
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            KernelEvents::REQUEST,
            Subscription::Prioritized("onKernelRequest", 100),
        )]
    }
}

impl Callable for AddRequestFormatsListener {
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
            "onKernelRequest" => {
                let Some(event) = event.downcast_ref::<RequestEvent>() else {
                    return Err(Box::new(
                        PhpException::new(
                            PhpClass::TypeError,
                            format!(
                                "{CLASS}::onKernelRequest(): Argument #1 ($event) must be of type {}",
                                RequestEvent::CLASS
                            ),
                        )
                        .throwable(),
                    ));
                };
                self.on_kernel_request(event);
                Ok(())
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for AddRequestFormatsListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
