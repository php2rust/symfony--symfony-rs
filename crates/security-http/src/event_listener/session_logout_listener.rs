//! Port of Symfony\Component\Security\Http\EventListener\SessionLogoutListener.php:
//! invalidates or migrates the session on logout.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EventListener/SessionLogoutListener.php

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_http_foundation::php_session::{Status, session_status};
use symfony_http_kernel::exception::Throwable as KernelThrowable;

use super::listener_call::event_as;
use crate::event::LogoutEvent;

/// `SessionLogoutListener::class`.
pub const CLASS: &str = "Symfony\\Component\\Security\\Http\\EventListener\\SessionLogoutListener";

/// `class SessionLogoutListener implements EventSubscriberInterface`.
#[derive(Debug)]
pub struct SessionLogoutListener {
    invalidate: bool,
}

/// PHP's `$invalidate` default is `true`.
impl Default for SessionLogoutListener {
    fn default() -> Self {
        Self::new(true)
    }
}

fn http(e: symfony_http_foundation::exception::Error) -> KernelThrowable {
    Arc::new(e)
}

impl SessionLogoutListener {
    /// `new SessionLogoutListener($invalidate)`: without it, the session
    /// keeps its data and gets a new id.
    pub const fn new(invalidate: bool) -> Self {
        Self { invalidate }
    }

    /// `onLogout($event)`.
    ///
    /// # Errors
    ///
    /// What the session throws.
    pub fn on_logout(&self, event: &LogoutEvent) -> Result<(), KernelThrowable> {
        let session = event.get_request().with_mut(|r| {
            if !r.has_session(false) {
                return Ok(None);
            }
            let has_previous_session = r.has_previous_session()?;
            Ok(Some((r.get_session()?, has_previous_session)))
        });
        let Some((session, has_previous_session)) = session.map_err(http)? else {
            return Ok(());
        };

        // The native storage can only destroy a session that PHP has open
        if has_previous_session && session_status() != Status::Active {
            session.start().map_err(http)?;
        }

        if self.invalidate {
            session.invalidate(None).map_err(http)?;
        } else {
            session.migrate(true, None).map_err(http)?;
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
