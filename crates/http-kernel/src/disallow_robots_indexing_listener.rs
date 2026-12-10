//! Port of Symfony\Component\HttpKernel\EventListener\DisallowRobotsIndexingListener.php:
//! ensures that the application is not indexed by search engines, with an
//! `X-Robots-Tag: noindex` header on responses that have none.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel EventListener/DisallowRobotsIndexingListener.php

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};

use crate::event::ResponseEvent;
use crate::exception::{PhpClass, PhpException, Throwable};
use crate::http_kernel::KernelEvents;

/// `Symfony\Component\HttpKernel\EventListener\DisallowRobotsIndexingListener`.
pub const CLASS: &str =
    "Symfony\\Component\\HttpKernel\\EventListener\\DisallowRobotsIndexingListener";

const HEADER_NAME: &str = "X-Robots-Tag";

/// `DisallowRobotsIndexingListener`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DisallowRobotsIndexingListener;

impl DisallowRobotsIndexingListener {
    /// `onResponse($event)`.
    ///
    /// # Errors
    ///
    /// None in practice: the header is not `Set-Cookie`.
    #[expect(
        clippy::unused_self,
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn on_response(&self, event: &ResponseEvent) -> Result<(), Throwable> {
        event.get_response().with_mut(|response| {
            if response.headers().has(HEADER_NAME) {
                return Ok(());
            }
            response
                .headers_mut()
                .set(HEADER_NAME.as_bytes(), "noindex", true)
                .map_err(|e| Arc::new(e) as Throwable)
        })
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            KernelEvents::RESPONSE,
            Subscription::Prioritized("onResponse", -255),
        )]
    }
}

impl Callable for DisallowRobotsIndexingListener {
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
            "onResponse" => {
                let Some(event) = event.downcast_ref::<ResponseEvent>() else {
                    return Err(Box::new(
                        PhpException::new(
                            PhpClass::TypeError,
                            format!(
                                "{CLASS}::onResponse(): Argument #1 ($event) must be of type {}",
                                ResponseEvent::CLASS
                            ),
                        )
                        .throwable(),
                    ));
                };
                self.on_response(event)
                    .map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for DisallowRobotsIndexingListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
