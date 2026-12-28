//! Port of Symfony\Component\Security\Http\EventListener\CookieClearingLogoutListener.php:
//! clears cookies on logout.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EventListener/CookieClearingLogoutListener.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpString;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_http_foundation::header_bag::ClearCookie;
use symfony_http_foundation::request::Request;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::ResponseEvent;
use symfony_http_kernel::exception::Throwable as KernelThrowable;
use symfony_http_kernel::weak_map::WeakMap;

use super::listener_call::event_as;
use crate::event::LogoutEvent;

/// `CookieClearingLogoutListener::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\CookieClearingLogoutListener";

/// The data of one cookie to clear: `path`, `domain` and the optional
/// `secure`, `samesite` and `partitioned` keys.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CookieData {
    /// `path`.
    pub path: Option<String>,
    /// `domain`.
    pub domain: Option<String>,
    /// `secure` (`false` when not set).
    pub secure: Option<bool>,
    /// `samesite`.
    pub samesite: Option<String>,
    /// `partitioned` (`false` when not set).
    pub partitioned: Option<bool>,
}

/// `class CookieClearingLogoutListener implements EventSubscriberInterface`.
pub struct CookieClearingLogoutListener {
    cookies: Vec<(String, CookieData)>,
    /// The requests whose logout set no response yet.
    pending_requests: WeakMap<Request, ()>,
}

impl CookieClearingLogoutListener {
    /// `new CookieClearingLogoutListener($cookies)`: the cookies by name.
    pub fn new(cookies: Vec<(String, CookieData)>) -> Self {
        Self {
            cookies,
            pending_requests: WeakMap::default(),
        }
    }

    /// `onLogout($event)`: without a response, the controller of the logout
    /// route builds it, see [`Self::on_kernel_response`].
    ///
    /// # Errors
    ///
    /// What the response's header bag throws.
    pub fn on_logout(&self, event: &LogoutEvent) -> Result<(), KernelThrowable> {
        let Some(response) = event.get_response() else {
            self.pending_requests.set(event.get_request(), ());
            return Ok(());
        };

        self.clear_cookies(response)
    }

    /// `onKernelResponse($event)`.
    ///
    /// # Errors
    ///
    /// What the response's header bag throws.
    pub fn on_kernel_response(&self, event: &ResponseEvent) -> Result<(), KernelThrowable> {
        match self.pending_requests.take(event.get_request()) {
            Some(()) => self.clear_cookies(event.get_response()),
            None => Ok(()),
        }
    }

    fn clear_cookies(&self, response: &ResponseHandle) -> Result<(), KernelThrowable> {
        response.with_mut(|response| {
            for (cookie_name, cookie_data) in &self.cookies {
                response
                    .headers_mut()
                    .clear_cookie(
                        cookie_name,
                        cookie_data.path.as_deref(),
                        cookie_data.domain.as_deref(),
                        ClearCookie {
                            secure: cookie_data.secure.unwrap_or(false),
                            http_only: true,
                            same_site: cookie_data.samesite.as_deref().map(PhpString::from),
                            partitioned: cookie_data.partitioned.unwrap_or(false),
                        },
                    )
                    .map_err(|e| Arc::new(e) as KernelThrowable)?;
            }
            Ok(())
        })
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            LogoutEvent::CLASS,
            Subscription::Prioritized("onLogout", -255),
        )]
    }
}

impl Callable for CookieClearingLogoutListener {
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
            "onKernelResponse" => self
                .on_kernel_response(event_as(event, CLASS, method, ResponseEvent::CLASS)?)
                .map_err(|e| Box::new(e) as Throwable),
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for CookieClearingLogoutListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
