//! Port of Symfony\Component\Security\Http\RememberMe\ResponseListener.php:
//! adds the remember-me cookies of the request's attributes to the
//! response.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http RememberMe/ResponseListener.php

use php2rs_compatibility_tools::value::Value;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_http_foundation::cookie_object::CookieObject;
use symfony_http_kernel::event::ResponseEvent;
use symfony_http_kernel::exception::{PhpClass, PhpException};
use symfony_http_kernel::http_kernel::KernelEvents;

use crate::event_listener::listener_call::event_as;

/// `ResponseListener::class`.
pub const CLASS: &str = "Symfony\\Component\\Security\\Http\\RememberMe\\ResponseListener";

/// `ResponseListener::COOKIE_ATTR_NAME`.
pub const COOKIE_ATTR_NAME: &str = "_security_remember_me_cookie";

/// `ResponseListener::COOKIES_ATTR_NAME`: the cookies of all the remember-me
/// handlers called during the request.
pub const COOKIES_ATTR_NAME: &str = "_security_remember_me_cookies";

/// `class ResponseListener implements EventSubscriberInterface`.
#[derive(Debug, Default)]
pub struct ResponseListener;

impl ResponseListener {
    /// `onKernelResponse($event)`.
    ///
    /// # Errors
    ///
    /// The `TypeError` PHP throws when the attribute is not a cookie.
    #[expect(clippy::unused_self, reason = "upstream's instance method")]
    pub fn on_kernel_response(&self, event: &ResponseEvent) -> Result<(), PhpException> {
        if !event.is_main_request() {
            return Ok(());
        }

        let request = event.get_request();
        let response = event.get_response();

        let cookies = request.with(|r| {
            let attributes = r.attributes();
            let mut cookies: Vec<Value> = match attributes.get(COOKIES_ATTR_NAME, Value::Null) {
                Value::Array(cookies) => cookies.values().cloned().collect(),
                _ => Vec::new(),
            };
            if attributes.has(COOKIE_ATTR_NAME) {
                cookies.push(attributes.get(COOKIE_ATTR_NAME, Value::Null));
            }
            cookies
        });
        for cookie in cookies {
            let Some(cookie) = CookieObject::cookie(&cookie) else {
                return Err(PhpException::new(
                    PhpClass::TypeError,
                    format!(
                        "Symfony\\Component\\HttpFoundation\\ResponseHeaderBag::setCookie(): Argument #1 ($cookie) must be of type Symfony\\Component\\HttpFoundation\\Cookie, {} given",
                        cookie.debug_type()
                    ),
                ));
            };
            response.with_mut(|r| r.headers_mut().set_cookie(cookie));
        }

        Ok(())
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            KernelEvents::RESPONSE,
            Subscription::Method("onKernelResponse"),
        )]
    }
}

impl Callable for ResponseListener {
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
            "onKernelResponse" => self
                .on_kernel_response(event_as(event, CLASS, method, ResponseEvent::CLASS)?)
                .map_err(|e| Box::new(e) as Throwable),
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for ResponseListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
