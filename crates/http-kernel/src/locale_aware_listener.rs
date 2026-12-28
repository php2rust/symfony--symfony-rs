//! Port of Symfony\Component\HttpKernel\EventListener\LocaleAwareListener.php:
//! passes the current locale to the locale-aware services, and restores
//! their locales after a sub-request.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel EventListener/LocaleAwareListener.php
//!
//! The services are PHP objects (`LocaleAwareInterface`): their
//! `setLocale()` and `getLocale()` are called by name. `$localeAwareServices`
//! is an iterable, read once at the first use: a list, or a function that
//! gives the services (a container's tagged iterator).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpString, Thrown, Value, WeakHandle};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, SubscribedMethod,
    Subscription, UndefinedMethod,
};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::streamed_response::Stream;

use crate::event::{FinishRequestEvent, RequestEvent, ResponseEvent};
use crate::exception::{PhpClass, PhpException, Throwable};
use crate::http_kernel::KernelEvents;

/// `Symfony\Component\HttpKernel\EventListener\LocaleAwareListener`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\EventListener\\LocaleAwareListener";

/// A service's locales, by the service's key.
type Locales = Vec<(Key, Value)>;

#[derive(Default)]
struct State {
    /// `$storedLocales`, by request: a `\WeakMap`.
    stored_locales: Vec<(WeakHandle<Request>, Locales)>,
    /// `$initializedServices`.
    initialized_services: Vec<Key>,
    /// `$localeAwareServices` once it was iterated.
    services: Option<Arc<Locales>>,
}

/// The services of `$localeAwareServices`, with their keys.
type Services = dyn Fn() -> Result<Vec<(Key, Value)>, Throwable> + Send + Sync;

/// `LocaleAwareListener`.
#[derive(Clone)]
pub struct LocaleAwareListener {
    locale_aware_services: Arc<Services>,
    request_stack: RequestStack,
    state: Arc<Mutex<State>>,
}

impl LocaleAwareListener {
    /// `new LocaleAwareListener($localeAwareServices, $requestStack)`.
    pub fn new(locale_aware_services: Vec<(Key, Value)>, request_stack: RequestStack) -> Self {
        Self::with_iterable(move || Ok(locale_aware_services.clone()), request_stack)
    }

    /// `new LocaleAwareListener($localeAwareServices, $requestStack)` with
    /// an iterable that `services` iterates once, at the first use.
    pub fn with_iterable(
        services: impl Fn() -> Result<Vec<(Key, Value)>, Throwable> + Send + Sync + 'static,
        request_stack: RequestStack,
    ) -> Self {
        Self {
            locale_aware_services: Arc::new(services),
            request_stack,
            state: Arc::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `onKernelRequest($event)`: for a sub-request, the locales the
    /// listener set are kept to be restored.
    ///
    /// # Errors
    ///
    /// What a service's `getLocale()` or `setLocale()` throws (other
    /// than `\InvalidArgumentException` from `setLocale()`).
    pub fn on_kernel_request(&self, event: &RequestEvent) -> Result<(), Throwable> {
        let request = event.get_request();
        if !event.is_main_request() {
            let locales = self.get_current_locales()?;
            let mut state = self.state();
            state
                .stored_locales
                .retain(|(r, _)| !r.is(request) && r.upgrade().is_some());
            state.stored_locales.push((request.downgrade(), locales));
        }

        let (locale, default_locale) = request.with(|r| (r.get_locale(), r.get_default_locale()));
        self.set_locale(&locale, &default_locale, &[])
    }

    /// `onKernelResponse($event)`: the callback of a streamed response runs
    /// with the locale of its request.
    ///
    /// # Errors
    ///
    /// What a service's `getLocale()` throws.
    pub fn on_kernel_response(&self, event: &ResponseEvent) -> Result<(), Throwable> {
        let response = event.get_response();
        let Some(callback) = response.with(|r| r.stream().and_then(Stream::get_callback)) else {
            return Ok(());
        };

        let request = event.get_request().clone();
        let locales = self.get_current_locales()?;
        let listener = self.clone();

        response.with_mut(|r| {
            if let Some(stream) = r.stream_mut() {
                stream.set_callback(Arc::new(move || {
                    let previous_locales = listener.get_current_locales()?;
                    let (locale, default_locale) =
                        request.with(|r| (r.get_locale(), r.get_default_locale()));
                    listener.set_locale(&locale, &default_locale, &locales)?;

                    let result = callback();
                    listener.restore_locale(&request, &previous_locales)?;
                    result
                }));
            }
        });
        Ok(())
    }

    /// `onKernelFinishRequest($event)`: the parent request's locale (or
    /// the stored ones), or the request's default locale without a parent.
    ///
    /// # Errors
    ///
    /// What a service's `setLocale()` throws.
    pub fn on_kernel_finish_request(&self, event: &FinishRequestEvent) -> Result<(), Throwable> {
        let request = event.get_request();
        let stored_locales = {
            let mut state = self.state();
            match state.stored_locales.iter().position(|(r, _)| r.is(request)) {
                Some(at) => state.stored_locales.remove(at).1,
                None => Vec::new(),
            }
        };

        self.restore_locale(request, &stored_locales)
    }

    /// `getLocaleAwareServices()`: a tagged iterator runs its generator
    /// again on every iteration, which costs much more than iterating an
    /// array.
    fn get_locale_aware_services(&self) -> Result<Arc<Locales>, Throwable> {
        if let Some(services) = &self.state().services {
            return Ok(Arc::clone(services));
        }
        let services = Arc::new((self.locale_aware_services)()?);
        self.state().services = Some(Arc::clone(&services));
        Ok(services)
    }

    /// `getCurrentLocales()`.
    fn get_current_locales(&self) -> Result<Locales, Throwable> {
        let mut locales = Vec::new();
        for (key, service) in self.get_locale_aware_services()?.iter() {
            // a service the listener never set can hold no locale to restore
            if self.state().initialized_services.contains(key) {
                locales.push((key.clone(), call(service, "getLocale", &[])?));
            }
        }
        Ok(locales)
    }

    /// `restoreLocale($request, $storedLocales)`.
    fn restore_locale(
        &self,
        request: &RequestHandle,
        stored_locales: &[(Key, Value)],
    ) -> Result<(), Throwable> {
        let Some(parent_request) = self.request_stack.get_parent_request() else {
            let default_locale = request.with(Request::get_default_locale);
            for (_, service) in self.get_locale_aware_services()?.iter() {
                call(
                    service,
                    "setLocale",
                    &[Value::String(default_locale.clone())],
                )?;
            }

            return Ok(());
        };

        let (locale, default_locale) =
            parent_request.with(|r| (r.get_locale(), r.get_default_locale()));
        self.set_locale(&locale, &default_locale, stored_locales)
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![
            (
                KernelEvents::REQUEST,
                Subscription::Keyed(SubscribedMethod {
                    method: "onKernelRequest",
                    priority: Some(15),
                    after: vec![
                        "Symfony\\Component\\HttpKernel\\EventListener\\LocaleListener::onKernelRequest",
                    ],
                    ..SubscribedMethod::default()
                }),
            ),
            (
                KernelEvents::RESPONSE,
                Subscription::Methods(vec![("onKernelResponse", -255)]),
            ),
            (
                KernelEvents::FINISH_REQUEST,
                Subscription::Methods(vec![("onKernelFinishRequest", -15)]),
            ),
        ]
    }

    fn set_locale(
        &self,
        locale: &PhpString,
        default_locale: &PhpString,
        stored_locales: &[(Key, Value)],
    ) -> Result<(), Throwable> {
        for (key, service) in self.get_locale_aware_services()?.iter() {
            let locale = stored_locales
                .iter()
                .find(|(k, v)| k == key && !v.is_null())
                .map_or_else(|| Value::String(locale.clone()), |(_, v)| v.clone());
            match call(service, "setLocale", &[locale]) {
                Ok(_) => {}
                Err(e) if is_invalid_argument(&e) => {
                    call(
                        service,
                        "setLocale",
                        &[Value::String(default_locale.clone())],
                    )?;
                }
                Err(e) => return Err(e),
            }

            let mut state = self.state();
            if !state.initialized_services.contains(key) {
                state.initialized_services.push(key.clone());
            }
        }
        Ok(())
    }
}

/// `$e instanceof \InvalidArgumentException`: PHP's class, or a Symfony
/// component's `Exception\InvalidArgumentException`, which extends it.
fn is_invalid_argument(e: &Throwable) -> bool {
    e.downcast_ref::<Thrown>().is_some_and(|t| {
        let class = t.class.trim_start_matches('\\');
        class == "InvalidArgumentException"
            || (class.starts_with("Symfony\\")
                && class.ends_with("\\Exception\\InvalidArgumentException"))
    })
}

/// `$service->$method(...$arguments)`.
fn call(service: &Value, method: &str, arguments: &[Value]) -> Result<Value, Throwable> {
    let error = |message: String| Arc::new(Thrown::new("Error", message, 0)) as Throwable;
    let Value::Object(object) = service else {
        let on = match service {
            Value::Null => "null",
            Value::Bool(_) => "bool",
            Value::Int(_) => "int",
            Value::Float(_) => "float",
            Value::String(_) => "string",
            _ => "array",
        };
        return Err(error(format!(
            "Call to a member function {method}() on {on}"
        )));
    };
    match object.call_method(method, arguments) {
        Some(result) => result.map_err(|e| Arc::new(e) as Throwable),
        None => Err(error(format!(
            "Call to undefined method {}::{method}()",
            object.class()
        ))),
    }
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

impl Callable for LocaleAwareListener {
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
        let result = match method {
            "onKernelRequest" => {
                let event = event
                    .downcast_ref::<RequestEvent>()
                    .ok_or_else(|| type_error(method, RequestEvent::CLASS))?;
                self.on_kernel_request(event)
            }
            "onKernelResponse" => {
                let event = event
                    .downcast_ref::<ResponseEvent>()
                    .ok_or_else(|| type_error(method, ResponseEvent::CLASS))?;
                self.on_kernel_response(event)
            }
            "onKernelFinishRequest" => {
                let event = event
                    .downcast_ref::<FinishRequestEvent>()
                    .ok_or_else(|| type_error(method, FinishRequestEvent::CLASS))?;
                self.on_kernel_finish_request(event)
            }
            other => return Err(UndefinedMethod::error(CLASS, other)),
        };
        result.map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
    }
}

impl EventSubscriber for LocaleAwareListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
