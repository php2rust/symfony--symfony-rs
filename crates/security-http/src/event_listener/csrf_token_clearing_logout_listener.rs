//! Port of Symfony\Component\Security\Http\EventListener\CsrfTokenClearingLogoutListener.php:
//! clears the CSRF tokens on logout.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EventListener/CsrfTokenClearingLogoutListener.php

use std::any::Any;
use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_http_kernel::exception::Throwable as KernelThrowable;
use symfony_security_csrf::token_storage::{ClearableTokenStorageInterface, SessionTokenStorage};

use super::listener_call::event_as;
use crate::event::LogoutEvent;

/// `CsrfTokenClearingLogoutListener::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\CsrfTokenClearingLogoutListener";

/// `class CsrfTokenClearingLogoutListener implements EventSubscriberInterface`.
pub struct CsrfTokenClearingLogoutListener {
    csrf_token_storage: Arc<dyn ClearableTokenStorageInterface>,
}

impl CsrfTokenClearingLogoutListener {
    /// `new CsrfTokenClearingLogoutListener($csrfTokenStorage)`.
    pub fn new(csrf_token_storage: Arc<dyn ClearableTokenStorageInterface>) -> Self {
        Self { csrf_token_storage }
    }

    /// `onLogout($event)`.
    ///
    /// # Errors
    ///
    /// What the request's session or the storage throws.
    pub fn on_logout(&self, event: &LogoutEvent) -> Result<(), KernelThrowable> {
        let storage: &dyn Any = self.csrf_token_storage.as_ref();
        if storage.is::<SessionTokenStorage>()
            && !event
                .get_request()
                .with_mut(symfony_http_foundation::request::Request::has_previous_session)
                .map_err(|e| Arc::new(e) as KernelThrowable)?
        {
            return Ok(());
        }

        self.csrf_token_storage
            .clear()
            .map_err(|e| Arc::new(e) as KernelThrowable)
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(LogoutEvent::CLASS, Subscription::Method("onLogout"))]
    }
}

impl Callable for CsrfTokenClearingLogoutListener {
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

impl EventSubscriber for CsrfTokenClearingLogoutListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
