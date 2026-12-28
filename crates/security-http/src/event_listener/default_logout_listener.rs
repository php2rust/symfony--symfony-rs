//! Port of Symfony\Component\Security\Http\EventListener\DefaultLogoutListener.php:
//! redirects to the target URL after a logout, when no other listener set
//! a response.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EventListener/DefaultLogoutListener.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Handle;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_http_kernel::exception::Throwable as KernelThrowable;

use super::listener_call::event_as;
use crate::event::LogoutEvent;
use crate::http_utils::HttpUtils;

/// `DefaultLogoutListener::class`.
pub const CLASS: &str = "Symfony\\Component\\Security\\Http\\EventListener\\DefaultLogoutListener";

/// `class DefaultLogoutListener implements EventSubscriberInterface`.
pub struct DefaultLogoutListener {
    http_utils: Arc<HttpUtils>,
    target_url: String,
}

impl DefaultLogoutListener {
    /// `new DefaultLogoutListener($httpUtils, $targetUrl)` (`/` by default).
    pub fn new(http_utils: Arc<HttpUtils>, target_url: Option<&str>) -> Self {
        Self {
            http_utils,
            target_url: target_url.unwrap_or("/").to_owned(),
        }
    }

    /// `onLogout($event)`.
    ///
    /// # Errors
    ///
    /// What the HTTP utilities throw.
    pub fn on_logout(&self, event: &mut LogoutEvent) -> Result<(), KernelThrowable> {
        if event.get_response().is_some() {
            return Ok(());
        }

        let response = event.get_request().with_mut(|r| {
            self.http_utils
                .create_redirect_response(r, self.target_url.as_bytes(), 302)
        })?;
        event.set_response(Handle::new(response.into()));
        Ok(())
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            LogoutEvent::CLASS,
            Subscription::Prioritized("onLogout", 64),
        )]
    }
}

impl Callable for DefaultLogoutListener {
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

impl EventSubscriber for DefaultLogoutListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
