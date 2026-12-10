//! Port of Symfony\Component\HttpKernel\EventListener\ValidateRequestListener.php:
//! validates the main request: its client IPs when proxies are trusted
//! (conflicting forwarded headers throw `ConflictingHeadersException`),
//! and its host (a suspicious host throws).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel EventListener/ValidateRequestListener.php

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_foundation::request::Request;

use crate::event::RequestEvent;
use crate::exception::{PhpClass, PhpException, Throwable};
use crate::http_kernel::KernelEvents;

/// `Symfony\Component\HttpKernel\EventListener\ValidateRequestListener`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\EventListener\\ValidateRequestListener";

/// `ValidateRequestListener`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ValidateRequestListener;

impl ValidateRequestListener {
    /// `onKernelRequest($event)`: performs the validation.
    ///
    /// # Errors
    ///
    /// `ConflictingHeadersException` or `SuspiciousOperationException`.
    #[expect(
        clippy::unused_self,
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn on_kernel_request(&self, event: &RequestEvent) -> Result<(), Throwable> {
        if !event.is_main_request() {
            return Ok(());
        }
        event
            .get_request()
            .with_mut(|request| {
                if !Request::get_trusted_proxies().is_empty() {
                    request.get_client_ips()?;
                }

                request.get_host().map(|_| ())
            })
            .map_err(|e| Arc::new(e) as Throwable)
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            KernelEvents::REQUEST,
            Subscription::Methods(vec![("onKernelRequest", 256)]),
        )]
    }
}

impl Callable for ValidateRequestListener {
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
                self.on_kernel_request(event)
                    .map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for ValidateRequestListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
