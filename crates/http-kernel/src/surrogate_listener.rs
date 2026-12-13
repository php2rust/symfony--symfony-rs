//! Port of Symfony\Component\HttpKernel\EventListener\SurrogateListener.php:
//! adds a `Surrogate-Control` header when the main response needs to be
//! parsed for surrogates.
//!
//! `$kernel instanceof HttpCache` is
//! [`HttpKernelInterface::as_http_cache()`](crate::http_kernel::HttpKernelInterface::as_http_cache).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel EventListener/SurrogateListener.php

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};

use crate::event::ResponseEvent;
use crate::exception::{PhpClass, PhpException, Throwable};
use crate::http_cache::SurrogateInterface;
use crate::http_kernel::KernelEvents;

/// `Symfony\Component\HttpKernel\EventListener\SurrogateListener`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\EventListener\\SurrogateListener";

/// `SurrogateListener`.
#[derive(Clone, Default)]
pub struct SurrogateListener {
    surrogate: Option<Arc<dyn SurrogateInterface>>,
}

impl SurrogateListener {
    /// `new SurrogateListener($surrogate)`.
    pub fn new(surrogate: Option<Arc<dyn SurrogateInterface>>) -> Self {
        Self { surrogate }
    }

    /// `onKernelResponse($event)`.
    ///
    /// # Errors
    ///
    /// What `addSurrogateControl()` throws.
    pub fn on_kernel_response(&self, event: &ResponseEvent) -> Result<(), Throwable> {
        if !event.is_main_request() {
            return Ok(());
        }

        let mut surrogate = self.surrogate.clone();
        if let Some(cache) = event.get_kernel().as_http_cache() {
            let cache_surrogate = cache.get_surrogate();
            let other_name = matches!(
                (&self.surrogate, cache_surrogate),
                (Some(own), Some(theirs)) if own.get_name() != theirs.get_name()
            );
            if !other_name {
                surrogate = cache_surrogate.cloned();
            }
        }

        let Some(surrogate) = surrogate else {
            return Ok(());
        };

        surrogate.add_surrogate_control(event.get_response())
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            KernelEvents::RESPONSE,
            Subscription::Method("onKernelResponse"),
        )]
    }
}

impl Callable for SurrogateListener {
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
            "onKernelResponse" => {
                let Some(event) = event.downcast_ref::<ResponseEvent>() else {
                    return Err(Box::new(
                        PhpException::new(
                            PhpClass::TypeError,
                            format!(
                                "{CLASS}::onKernelResponse(): Argument #1 ($event) must be of type {}",
                                ResponseEvent::CLASS
                            ),
                        )
                        .throwable(),
                    ));
                };
                self.on_kernel_response(event)
                    .map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for SurrogateListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
