//! Port of Symfony\Component\Security\Http\EventListener\ClearSiteDataLogoutListener.php:
//! sets the `Clear-Site-Data` header on logout.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EventListener/ClearSiteDataLogoutListener.php

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable as KernelThrowable};

use super::listener_call::event_as;
use crate::event::LogoutEvent;

/// `ClearSiteDataLogoutListener::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\ClearSiteDataLogoutListener";

const HEADER_NAME: &str = "Clear-Site-Data";

/// `class ClearSiteDataLogoutListener implements EventSubscriberInterface`.
pub struct ClearSiteDataLogoutListener {
    cookie_value: Vec<String>,
}

impl ClearSiteDataLogoutListener {
    /// `new ClearSiteDataLogoutListener($cookieValue)`: the values of the
    /// header, `*` or a subset of `cache`, `cookies`, `storage`,
    /// `clientHints`, `executionContexts`, `prefetchCache` and
    /// `prerenderCache`.
    pub fn new(cookie_value: Vec<String>) -> Self {
        Self { cookie_value }
    }

    /// `onLogout($event)`.
    ///
    /// # Errors
    ///
    /// What the response's header bag throws, or the `Error` PHP throws
    /// without a response.
    pub fn on_logout(&self, event: &LogoutEvent) -> Result<(), KernelThrowable> {
        let Some(response) = event.get_response() else {
            return Err(Arc::new(PhpException::new(
                PhpClass::Error,
                "Call to a member function set() on null",
            )));
        };

        response.with_mut(|response| {
            if response.headers().has(HEADER_NAME) {
                return Ok(());
            }
            let value = self
                .cookie_value
                .iter()
                .map(|v| format!("\"{v}\""))
                .collect::<Vec<_>>()
                .join(", ");
            response
                .headers_mut()
                .set(HEADER_NAME.as_bytes(), value.as_str(), true)
                .map_err(|e| Arc::new(e) as KernelThrowable)
        })
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(LogoutEvent::CLASS, Subscription::Method("onLogout"))]
    }
}

impl Callable for ClearSiteDataLogoutListener {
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

impl EventSubscriber for ClearSiteDataLogoutListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
