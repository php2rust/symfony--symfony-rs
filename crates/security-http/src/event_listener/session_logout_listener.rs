//! Port of Symfony\Component\Security\Http\EventListener\SessionLogoutListener.php:
//! invalidates the session on logout.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EventListener/SessionLogoutListener.php

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_http_kernel::exception::Throwable as KernelThrowable;

use super::listener_call::event_as;
use crate::event::LogoutEvent;

/// `SessionLogoutListener::class`.
pub const CLASS: &str = "Symfony\\Component\\Security\\Http\\EventListener\\SessionLogoutListener";

/// `class SessionLogoutListener implements EventSubscriberInterface`.
#[derive(Debug, Default)]
pub struct SessionLogoutListener;

impl SessionLogoutListener {
    /// `onLogout($event)`.
    ///
    /// # Errors
    ///
    /// What the session throws.
    #[expect(clippy::unused_self, reason = "upstream's instance method")]
    pub fn on_logout(&self, event: &LogoutEvent) -> Result<(), KernelThrowable> {
        let session = event.get_request().with_mut(|r| {
            if r.has_session(false) {
                r.get_session().map(Some)
            } else {
                Ok(None)
            }
        });
        if let Some(session) = session.map_err(|e| Arc::new(e) as KernelThrowable)? {
            session
                .invalidate(None)
                .map_err(|e| Arc::new(e) as KernelThrowable)?;
        }

        Ok(())
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(LogoutEvent::CLASS, Subscription::Method("onLogout"))]
    }
}

impl Callable for SessionLogoutListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        match method {
            "onLogout" => self
                .on_logout(event_as(event, CLASS, method, LogoutEvent::CLASS)?)
                .map_err(|e| Box::new(e) as Throwable),
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for SessionLogoutListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
