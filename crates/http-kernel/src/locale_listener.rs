//! Port of Symfony\Component\HttpKernel\EventListener\LocaleListener.php:
//! initializes the request's locale from the `_locale` attribute (or the
//! `Accept-Language` header when enabled), and the router's context
//! `_locale` parameter.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel EventListener/LocaleListener.php
//!
//! `setDefaultLocale(KernelEvent $event)` takes the event's request here
//! ([`LocaleListener::set_default_locale`]); called as a listener, any
//! kernel event gives it.

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, SubscribedMethod,
    Subscription, UndefinedMethod,
};
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};

use crate::event::{
    ControllerArgumentsEvent, ControllerEvent, ExceptionEvent, FinishRequestEvent, RequestEvent,
    ResponseEvent, TerminateEvent, ViewEvent,
};
use crate::exception::{PhpClass, PhpException, Throwable};
use crate::http_kernel::KernelEvents;
use crate::router_listener::RequestContextAwareInterface;

/// `Symfony\Component\HttpKernel\EventListener\LocaleListener`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\EventListener\\LocaleListener";

/// `LocaleListener`.
pub struct LocaleListener {
    request_stack: RequestStack,
    default_locale: PhpString,
    router: Option<Arc<dyn RequestContextAwareInterface>>,
    use_accept_language_header: bool,
    enabled_locales: Vec<String>,
}

impl LocaleListener {
    /// `new LocaleListener($requestStack, $defaultLocale, $router,
    /// $useAcceptLanguageHeader, $enabledLocales)`: the enabled locales,
    /// when there are any, start with the default one, without empty
    /// values or duplicates.
    pub fn new(
        request_stack: RequestStack,
        default_locale: impl Into<PhpString>,
        router: Option<Arc<dyn RequestContextAwareInterface>>,
        use_accept_language_header: bool,
        enabled_locales: &PhpArray,
    ) -> Self {
        let default_locale = default_locale.into();
        let mut locales = Vec::new();
        if !enabled_locales.is_empty() {
            let given = enabled_locales
                .iter()
                .map(|(_, v)| v)
                .filter(|v| v.is_truthy())
                .map(text);
            for locale in
                std::iter::once(default_locale.to_string_lossy().into_owned()).chain(given)
            {
                if !locales.contains(&locale) {
                    locales.push(locale);
                }
            }
        }
        Self {
            request_stack,
            default_locale,
            router,
            use_accept_language_header,
            enabled_locales: locales,
        }
    }

    /// `new LocaleListener($requestStack, $defaultLocale)`.
    pub fn with_default(request_stack: RequestStack, default_locale: impl Into<PhpString>) -> Self {
        Self::new(request_stack, default_locale, None, false, &PhpArray::new())
    }

    /// `setDefaultLocale($event)`, given the event's request.
    pub fn set_default_locale(&self, request: &RequestHandle) {
        request.with_mut(|r| r.set_default_locale(self.default_locale.clone()));
        self.set_router_locale(self.default_locale.clone());
    }

    /// `onKernelRequest($event)`.
    ///
    /// # Errors
    ///
    /// A malformed `Accept-Language` header.
    pub fn on_kernel_request(&self, event: &RequestEvent) -> Result<(), Throwable> {
        let request = event.get_request();

        self.set_locale(request)?;
        let locale = request.with(symfony_http_foundation::request::Request::get_locale);
        self.set_router_locale(locale);
        Ok(())
    }

    /// `onKernelFinishRequest($event)`: the parent request's locale, or
    /// the default one, back in the router's context.
    pub fn on_kernel_finish_request(&self, _event: &FinishRequestEvent) {
        let locale = self.request_stack.get_parent_request().map_or_else(
            || self.default_locale.clone(),
            |parent| parent.with(symfony_http_foundation::request::Request::get_locale),
        );
        self.set_router_locale(locale);
    }

    fn set_locale(&self, request: &RequestHandle) -> Result<(), Throwable> {
        request
            .with_mut(|request| {
                let locale = request.attributes().get("_locale", Value::Null);
                if locale.is_truthy() {
                    request.set_locale(PhpString::from(text(&locale)));
                } else if self.use_accept_language_header {
                    if !request.get_languages()?.is_empty() {
                        let enabled: Vec<&str> =
                            self.enabled_locales.iter().map(String::as_str).collect();
                        if let Some(preferred) = request.get_preferred_language(Some(&enabled))?
                            && !preferred.is_empty()
                            && preferred.as_bytes() != b"0"
                        {
                            request.set_locale(preferred);
                        }
                    }
                    request
                        .attributes_mut()
                        .set("_vary_by_language", Value::Bool(true));
                }
                Ok(())
            })
            .map_err(|e: symfony_http_foundation::exception::Error| Arc::new(e) as Throwable)
    }

    fn set_router_locale(&self, locale: PhpString) {
        if let Some(router) = &self.router {
            router
                .get_context()
                .with_mut(|c| c.set_parameter(b"_locale", Value::String(locale)).clone());
        }
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![
            (
                KernelEvents::REQUEST,
                Subscription::KeyedMethods(vec![
                    SubscribedMethod {
                        method: "setDefaultLocale",
                        priority: Some(100),
                        ..SubscribedMethod::default()
                    },
                    // needs the _locale attribute set by the router
                    SubscribedMethod {
                        method: "onKernelRequest",
                        priority: Some(16),
                        after: vec![crate::router_listener::CLASS],
                        ..SubscribedMethod::default()
                    },
                ]),
            ),
            (
                KernelEvents::FINISH_REQUEST,
                Subscription::Methods(vec![("onKernelFinishRequest", 0)]),
            ),
        ]
    }
}

/// A value as `(string)` gives it.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// The request of any kernel event.
fn kernel_event_request(event: &dyn EventObject) -> Option<RequestHandle> {
    if let Some(e) = event.downcast_ref::<RequestEvent>() {
        return Some(e.get_request().clone());
    }
    if let Some(e) = event.downcast_ref::<FinishRequestEvent>() {
        return Some(e.get_request().clone());
    }
    if let Some(e) = event.downcast_ref::<ResponseEvent>() {
        return Some(e.get_request().clone());
    }
    if let Some(e) = event.downcast_ref::<ExceptionEvent>() {
        return Some(e.get_request().clone());
    }
    if let Some(e) = event.downcast_ref::<ViewEvent>() {
        return Some(e.get_request().clone());
    }
    if let Some(e) = event.downcast_ref::<TerminateEvent>() {
        return Some(e.get_request().clone());
    }
    if let Some(e) = event.downcast_ref::<ControllerEvent>() {
        return Some(e.get_request());
    }
    event
        .downcast_ref::<ControllerArgumentsEvent>()
        .map(ControllerArgumentsEvent::get_request)
}

fn type_error(method: &str, class: &str) -> symfony_event_dispatcher::Throwable {
    Box::new(
        PhpException::new(
            PhpClass::TypeError,
            format!("{CLASS}::{method}(): Argument #1 ($event) must be of type {class}"),
        )
        .throwable(),
    )
}

impl Callable for LocaleListener {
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
            "setDefaultLocale" => {
                let request = kernel_event_request(event).ok_or_else(|| {
                    type_error(method, "Symfony\\Component\\HttpKernel\\Event\\KernelEvent")
                })?;
                self.set_default_locale(&request);
                Ok(())
            }
            "onKernelRequest" => {
                let event = event
                    .downcast_ref::<RequestEvent>()
                    .ok_or_else(|| type_error(method, RequestEvent::CLASS))?;
                self.on_kernel_request(event)
                    .map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
            }
            "onKernelFinishRequest" => {
                let event = event
                    .downcast_ref::<FinishRequestEvent>()
                    .ok_or_else(|| type_error(method, FinishRequestEvent::CLASS))?;
                self.on_kernel_finish_request(event);
                Ok(())
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for LocaleListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
