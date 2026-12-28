//! Port of Symfony\Component\HttpKernel\Tests\EventListener\LocaleListenerTest.php.
//!
//! The mocked router and `RequestContext` (`getContext()` and
//! `setParameter('_locale', ...)` each expected once) are a router stub
//! counting its `getContext()` calls over a shared context, whose
//! `_locale` parameter is read after. `session_name()`'s cookie is
//! `PHPSESSID`, PHP's default.
//!
//! Upstream: symfony/http-kernel Tests/EventListener/LocaleListenerTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_http_kernel::controller::ResponseHandle;
use php2rs_rustfony_http_kernel::event::{FinishRequestEvent, RequestEvent};
use php2rs_rustfony_http_kernel::exception::Throwable;
use php2rs_rustfony_http_kernel::http_kernel::{HttpKernelInterface, KernelEvents};
use php2rs_rustfony_http_kernel::locale_listener::LocaleListener;
use php2rs_rustfony_http_kernel::router_listener::RequestContextAwareInterface;
use symfony_event_dispatcher::{EventSubscriber, SubscribedMethod, Subscription};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;
use symfony_routing::request_context::RequestContext;

/// `$this->createStub(HttpKernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

/// A router stub over a shared context, counting `getContext()` calls.
struct Router {
    context: Handle<RequestContext>,
    calls: AtomicUsize,
}

impl Default for Router {
    /// `new RequestContext()` behind the stub.
    fn default() -> Self {
        Self {
            context: Handle::new(RequestContext::default()),
            calls: AtomicUsize::new(0),
        }
    }
}

impl RequestContextAwareInterface for Router {
    fn get_context(&self) -> Handle<RequestContext> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.context.clone()
    }
}

impl Router {
    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    /// `$context->getParameter('_locale')`.
    fn locale(&self) -> Option<Value> {
        self.context.with(|c| c.parameter(b"_locale").cloned())
    }
}

fn create(uri: &str) -> RequestHandle {
    Handle::new(Request::create(uri).unwrap())
}

fn listener(default_locale: &str) -> LocaleListener {
    LocaleListener::with_default(RequestStack::default(), default_locale)
}

fn accepting(default_locale: &str, use_header: bool, enabled_locales: &PhpArray) -> LocaleListener {
    LocaleListener::new(
        RequestStack::default(),
        default_locale,
        None,
        use_header,
        enabled_locales,
    )
}

/// `getEvent($request)`.
fn get_event(request: &RequestHandle) -> RequestEvent {
    RequestEvent::new(
        Arc::new(StubKernel),
        request.clone(),
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
    )
}

fn locale(request: &RequestHandle) -> String {
    request.with(|r| r.get_locale().to_string_lossy().into_owned())
}

fn set_attribute(request: &RequestHandle, name: &str, value: &str) {
    request.with_mut(|r| r.attributes_mut().set(name, Value::string(value)));
}

const ACCEPT_LANGUAGE: &str = "fr-FR,fr;q=0.9,en-GB;q=0.8,en;q=0.7,en-US;q=0.6,es;q=0.5";

fn with_accept_language(header: &str) -> RequestHandle {
    let request = create("/");
    request.with_mut(|r| {
        r.headers_mut()
            .set(b"Accept-Language", header, true)
            .unwrap();
    });
    request
}

/// `setDefaultLocale()` then `onKernelRequest()`.
fn both(listener: &LocaleListener, request: &RequestHandle) {
    let event = get_event(request);
    listener.set_default_locale(event.get_request());
    listener.on_kernel_request(&event).unwrap();
}

#[test]
fn testIsAnEventSubscriber() {
    let listener: &dyn EventSubscriber = &listener("en");
    assert_eq!(
        LocaleListener::get_subscribed_events(),
        listener.subscribed_events()
    );
}

#[test]
fn testRegisteredEvent() {
    assert_eq!(
        vec![
            (
                KernelEvents::REQUEST,
                Subscription::KeyedMethods(vec![
                    SubscribedMethod {
                        method: "setDefaultLocale",
                        priority: Some(100),
                        ..SubscribedMethod::default()
                    },
                    SubscribedMethod {
                        method: "onKernelRequest",
                        priority: Some(16),
                        after: vec![php2rs_rustfony_http_kernel::router_listener::CLASS],
                        ..SubscribedMethod::default()
                    },
                ])
            ),
            (
                KernelEvents::FINISH_REQUEST,
                Subscription::Methods(vec![("onKernelFinishRequest", 0)])
            ),
        ],
        LocaleListener::get_subscribed_events()
    );
}

#[test]
fn testDefaultLocale() {
    let listener = listener("fr");
    let request = create("/");
    let event = get_event(&request);

    listener.set_default_locale(event.get_request());
    assert_eq!("fr", locale(&request));
}

#[test]
fn testLocaleFromRequestAttribute() {
    let request = create("/");
    request
        .with_mut(|r| r.cookies_mut().set("PHPSESSID", Value::string("value")))
        .unwrap();

    set_attribute(&request, "_locale", "es");
    let listener = listener("fr");
    let event = get_event(&request);

    listener.on_kernel_request(&event).unwrap();
    assert_eq!("es", locale(&request));
}

#[test]
fn testLocaleSetForRoutingContext() {
    let router = Arc::new(Router::default());

    let request = create("/");

    set_attribute(&request, "_locale", "es");
    let listener = LocaleListener::new(
        RequestStack::default(),
        "fr",
        Some(router.clone()),
        false,
        &PhpArray::new(),
    );
    listener.on_kernel_request(&get_event(&request)).unwrap();

    assert_eq!(1, router.calls());
    assert_eq!(Some(Value::string("es")), router.locale());
}

#[test]
fn testRouterResetWithParentRequestOnKernelFinishRequest() {
    let router = Arc::new(Router::default());

    let parent_request = create("/");
    parent_request.with_mut(|r| r.set_locale("es"));

    let request_stack = RequestStack::default();
    request_stack.push(parent_request);

    let sub_request = Handle::new(Request::default());
    request_stack.push(sub_request);

    let event = FinishRequestEvent::new(
        Arc::new(StubKernel),
        Handle::new(Request::default()),
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
        None,
    );

    let listener = LocaleListener::new(
        request_stack,
        "fr",
        Some(router.clone()),
        false,
        &PhpArray::new(),
    );
    listener.on_kernel_finish_request(&event);

    assert_eq!(1, router.calls());
    assert_eq!(Some(Value::string("es")), router.locale());
}

#[test]
fn testRequestLocaleIsNotOverridden() {
    let request = create("/");
    request.with_mut(|r| r.set_locale("de"));
    let listener = listener("fr");
    let event = get_event(&request);

    listener.on_kernel_request(&event).unwrap();
    assert_eq!("de", locale(&request));
}

#[test]
fn testRequestPreferredLocaleFromAcceptLanguageHeader() {
    let request = with_accept_language(ACCEPT_LANGUAGE);

    let listener = accepting("de", true, &php_array!["de", "fr"]);
    both(&listener, &request);
    assert_eq!("fr", locale(&request));
}

#[test]
fn testRequestDefaultLocaleIfNoAcceptLanguageHeaderIsPresent() {
    let request = Handle::new(Request::default());
    let listener = accepting("de", true, &php_array!["lt", "de"]);
    both(&listener, &request);
    assert_eq!("de", locale(&request));
}

#[test]
fn testRequestVaryByLanguageAttributeIsSetIfUsingAcceptLanguageHeader() {
    let request = Handle::new(Request::default());
    let listener = accepting("de", true, &php_array!["lt", "de"]);
    both(&listener, &request);
    assert!(
        Value::Bool(true)
            .identical(&request.with(|r| r.attributes().get("_vary_by_language", Value::Null)))
    );
}

#[test]
fn testRequestSecondPreferredLocaleFromAcceptLanguageHeader() {
    let request = with_accept_language(ACCEPT_LANGUAGE);
    let listener = accepting("de", true, &php_array!["de", "en"]);
    both(&listener, &request);
    assert_eq!("en", locale(&request));
}

#[test]
fn testDontUseAcceptLanguageHeaderIfNotEnabled() {
    let request = with_accept_language(ACCEPT_LANGUAGE);
    let listener = accepting("de", false, &php_array!["de", "en"]);
    both(&listener, &request);
    assert_eq!("de", locale(&request));
}

#[test]
fn testRequestUnavailablePreferredLocaleFromAcceptLanguageHeader() {
    let request = with_accept_language(ACCEPT_LANGUAGE);
    let listener = accepting("de", true, &php_array!["de", "it"]);
    both(&listener, &request);
    assert_eq!("de", locale(&request));
}

#[test]
fn testDefaultLocaleReturnedWhenNoAcceptLanguageMatchAndDefaultLocaleIsNotFirstEnabledLocale() {
    let request = with_accept_language("es;q=0.9,ja;q=0.8");

    // 'de' is the default locale but is NOT first in enabled_locales
    let listener = accepting("de", true, &php_array!["it", "fr", "de"]);
    both(&listener, &request);
    assert_eq!("de", locale(&request));
}

#[test]
fn testRequestNoLocaleFromAcceptLanguageHeader() {
    let request = with_accept_language(ACCEPT_LANGUAGE);
    let listener = accepting("de", true, &PhpArray::new());
    both(&listener, &request);
    assert_eq!("fr_FR", locale(&request));
}

#[test]
fn testRequestAttributeLocaleNotOverriddenFromAcceptLanguageHeader() {
    let request = with_accept_language(ACCEPT_LANGUAGE);
    set_attribute(&request, "_locale", "it");

    let listener = accepting("de", true, &php_array!["fr", "en"]);
    both(&listener, &request);
    assert_eq!("it", locale(&request));
}

#[test]
fn testEnabledLocalesFiltersEmptyValues() {
    let request = with_accept_language("es,fr;q=0.8,en;q=0.5");

    let listener = accepting("de", true, &php_array!["", Value::Null, "en", "fr"]);
    both(&listener, &request);

    assert_eq!("fr", locale(&request));
}

#[test]
fn testFinishRequestWithNoParentResetsRouterContextToDefault() {
    let router = Arc::new(Router::default());

    let request = create("/");
    set_attribute(&request, "_locale", "en");

    let request_stack = RequestStack::default();
    let listener = LocaleListener::new(
        request_stack,
        "fr",
        Some(router.clone()),
        false,
        &PhpArray::new(),
    );
    listener.on_kernel_request(&get_event(&request)).unwrap();

    assert_eq!(Some(Value::string("en")), router.locale());

    let event = FinishRequestEvent::new(
        Arc::new(StubKernel),
        request,
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
        None,
    );
    listener.on_kernel_finish_request(&event);

    assert_eq!(Some(Value::string("fr")), router.locale());
}

#[test]
fn testSetDefaultLocaleSetsRouterContext() {
    let router = Arc::new(Router::default());

    let listener = LocaleListener::new(
        RequestStack::default(),
        "fr",
        Some(router.clone()),
        false,
        &PhpArray::new(),
    );
    let request = create("/");
    let event = get_event(&request);
    listener.set_default_locale(event.get_request());

    assert_eq!(Some(Value::string("fr")), router.locale());
}
