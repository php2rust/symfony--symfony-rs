//! Port of `Tests/FirewallTest.php` and `Tests/FirewallMapTest.php`.
//!
//! The listeners PHPUnit mocks are recording listeners; a request matcher
//! mock answers a fixed value and counts its calls.
//!
//! Upstream: symfony/security-http Tests/FirewallTest.php Tests/FirewallMapTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Handle;
use php2rs_rustfony_security_http::Firewall;
use php2rs_rustfony_security_http::entry_point::AuthenticationEntryPointInterface;
use php2rs_rustfony_security_http::firewall::{
    ExceptionListener, ExceptionListenerOptions, FirewallListenerInterface,
};
use php2rs_rustfony_security_http::firewall_map::{
    FirewallExceptionListener, FirewallListeners, FirewallMap, FirewallMapInterface,
};
use php2rs_rustfony_security_http::http_utils::HttpUtils;
use symfony_event_dispatcher::{
    ContractsEventDispatcherInterface, EventDispatcher, EventDispatcherInterface,
    ListenerIntrospectionInterface,
};
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::streamed_response::Throwable as MatcherThrowable;
use symfony_http_kernel::event::{ExceptionEvent, FinishRequestEvent, RequestEvent};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable, same};
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelEvents};
use symfony_security_core::Error;
use symfony_security_core::authentication::authentication_trust_resolver::AuthenticationTrustResolver;
use symfony_security_core::authentication::token::storage::TokenStorage;
use symfony_security_core::exception::Class;

use crate::common::{collect_deprecations, kernel, request};

/// `createMock(ExceptionListener::class)`: keeps the exceptions of its
/// `onKernelException()` calls. (It has no `register()` to call.)
#[derive(Default)]
struct MockExceptionListener {
    exceptions: Mutex<Vec<Throwable>>,
}

impl FirewallExceptionListener for MockExceptionListener {
    fn on_kernel_exception(&self, event: &mut ExceptionEvent) -> Result<(), Throwable> {
        self.exceptions
            .lock()
            .unwrap()
            .push(Arc::clone(event.get_throwable()));
        Ok(())
    }
}

/// `createMock(FirewallMapInterface::class)`: gives `listeners` and
/// counts the calls.
struct MockMap {
    listeners: FirewallListeners,
    calls: AtomicUsize,
}

impl MockMap {
    fn new(listeners: FirewallListeners) -> Arc<Self> {
        Arc::new(Self {
            listeners,
            calls: AtomicUsize::new(0),
        })
    }
}

impl FirewallMapInterface for MockMap {
    fn get_listeners(&self, _: &RequestHandle) -> Result<FirewallListeners, Throwable> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.listeners.clone())
    }
}

/// A listener that supports every request and records its name.
struct NamedListener {
    name: &'static str,
    called: Arc<Mutex<Vec<&'static str>>>,
}

impl FirewallListenerInterface for NamedListener {
    fn class(&self) -> &'static str {
        "NamedListener"
    }

    fn supports(&self, _: &RequestHandle) -> Result<Option<bool>, Throwable> {
        Ok(Some(true))
    }

    fn authenticate(&self, _: &mut RequestEvent) -> Result<(), Throwable> {
        self.called.lock().unwrap().push(self.name);
        Ok(())
    }
}

fn main_request_event() -> RequestEvent {
    RequestEvent::new(
        kernel(),
        request(),
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
    )
}

/// `new \RuntimeException()`.
fn runtime_exception() -> Throwable {
    PhpException::new(PhpClass::RuntimeException, "").throwable()
}

fn exception_event(request: &RequestHandle, exception: Throwable) -> ExceptionEvent {
    ExceptionEvent::new(
        kernel(),
        request.clone(),
        <dyn HttpKernelInterface>::MAIN_REQUEST,
        exception,
        false,
        None,
    )
}

/// `new RequestEvent($kernel, $request,
/// HttpKernelInterface::MAIN_REQUEST)`.
fn request_event(request: &RequestHandle) -> RequestEvent {
    RequestEvent::new(
        kernel(),
        request.clone(),
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
    )
}

#[test]
fn testOnKernelExceptionCallsTheExceptionListenerWithoutRegisteringIt() {
    let request = request();
    let exception = runtime_exception();

    let exception_listener = Arc::new(MockExceptionListener::default());
    let map = MockMap::new(FirewallListeners {
        exception: Some(exception_listener.clone()),
        ..FirewallListeners::default()
    });

    let dispatcher = EventDispatcher::new();
    dispatcher
        .add_subscriber(Arc::new(Firewall::new(map.clone())))
        .unwrap();
    let listeners = || {
        [
            KernelEvents::REQUEST,
            KernelEvents::EXCEPTION,
            KernelEvents::FINISH_REQUEST,
        ]
        .map(|name| dispatcher.get_listeners(name).len())
    };
    let before = listeners();

    dispatcher
        .dispatch(&mut request_event(&request), Some(KernelEvents::REQUEST))
        .unwrap();

    assert_eq!(before, listeners());

    dispatcher
        .dispatch(
            &mut exception_event(&request, Arc::clone(&exception)),
            Some(KernelEvents::EXCEPTION),
        )
        .unwrap();

    assert_eq!(1, map.calls.load(Ordering::SeqCst));
    let exceptions = exception_listener.exceptions.lock().unwrap();
    assert_eq!(1, exceptions.len());
    assert!(same(&exceptions[0], &exception));
}

#[test]
fn testOnKernelExceptionIsANoopOnceTheRequestIsFinished() {
    let request = request();

    let exception_listener = Arc::new(MockExceptionListener::default());
    let map = MockMap::new(FirewallListeners {
        exception: Some(exception_listener.clone()),
        ..FirewallListeners::default()
    });

    let firewall = Firewall::new(map);
    firewall
        .on_kernel_request(&mut request_event(&request))
        .unwrap();
    firewall.on_kernel_finish_request(&FinishRequestEvent::new(
        kernel(),
        request.clone(),
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
        None,
    ));
    firewall
        .on_kernel_exception(&mut exception_event(&request, runtime_exception()))
        .unwrap();

    assert_eq!(0, exception_listener.exceptions.lock().unwrap().len());
}

#[test]
fn testPassingAnEventDispatcherIsDeprecated() {
    let (_, deprecations) = collect_deprecations(|| {
        Firewall::with_dispatcher(
            MockMap::new(FirewallListeners::default()),
            Arc::new(EventDispatcher::new()),
        )
    });

    assert_eq!(
        vec![
            "Since symfony/security-http 8.2: Passing an event dispatcher to \"Symfony\\Component\\Security\\Http\\Firewall::__construct()\" is deprecated, the argument will be removed in 9.0."
        ],
        deprecations
    );
}

#[test]
fn testOnKernelRequestStopsWhenThereIsAResponse() {
    let called = Arc::new(Mutex::new(Vec::new()));
    let listener: Arc<dyn FirewallListenerInterface> = Arc::new(NamedListener {
        name: "listener",
        called: called.clone(),
    });
    let map = MockMap::new(FirewallListeners {
        authentication: vec![listener.clone(), listener],
        ..FirewallListeners::default()
    });

    let mut event = main_request_event();
    event.set_response(Handle::new(Response::default()));

    let firewall = Firewall::new(map.clone());
    firewall.on_kernel_request(&mut event).unwrap();

    assert_eq!(map.calls.load(Ordering::SeqCst), 1);
    assert_eq!(called.lock().unwrap().len(), 1);
}

#[test]
fn testOnKernelRequestWithSubRequest() {
    let map = MockMap::new(FirewallListeners::default());
    let mut event = RequestEvent::new(
        kernel(),
        request(),
        Some(<dyn HttpKernelInterface>::SUB_REQUEST),
    );

    let firewall = Firewall::new(map.clone());
    firewall.on_kernel_request(&mut event).unwrap();

    assert_eq!(map.calls.load(Ordering::SeqCst), 0);
    assert!(!event.has_response());
}

#[test]
fn testFirewallListenersAreCalled() {
    let called = Arc::new(Mutex::new(Vec::new()));
    let listener = |name| -> Arc<dyn FirewallListenerInterface> {
        Arc::new(NamedListener {
            name,
            called: called.clone(),
        })
    };
    let map = MockMap::new(FirewallListeners {
        authentication: vec![
            listener("firewallListener"),
            listener("callableFirewallListener"),
        ],
        ..FirewallListeners::default()
    });

    let firewall = Firewall::new(map);
    firewall
        .on_kernel_request(&mut main_request_event())
        .unwrap();

    assert_eq!(
        *called.lock().unwrap(),
        ["firewallListener", "callableFirewallListener"]
    );
}

/// `createMock(RequestMatcherInterface::class)` answering `matches`.
#[derive(Debug)]
struct MockMatcher {
    matches: bool,
    calls: AtomicUsize,
}

impl MockMatcher {
    fn new(matches: bool) -> Arc<Self> {
        Arc::new(Self {
            matches,
            calls: AtomicUsize::new(0),
        })
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl RequestMatcherInterface for MockMatcher {
    fn matches(&self, _: &mut Request) -> Result<bool, MatcherThrowable> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.matches)
    }
}

/// `[static function () {}]`: one listener.
fn listeners(exception: Option<Arc<dyn FirewallExceptionListener>>) -> FirewallListeners {
    let listener: Arc<dyn FirewallListenerInterface> = Arc::new(NamedListener {
        name: "listener",
        called: Arc::default(),
    });
    FirewallListeners {
        authentication: vec![listener],
        exception,
        logout: None,
    }
}

/// The map's answer is the entry `expected`: same listener and
/// exception listener objects.
fn assert_same_listeners(actual: &FirewallListeners, expected: &FirewallListeners) {
    assert_eq!(actual.authentication.len(), 1);
    assert!(Arc::ptr_eq(
        &actual.authentication[0],
        &expected.authentication[0]
    ));
    let (Some(a), Some(e)) = (&actual.exception, &expected.exception) else {
        panic!("an exception listener");
    };
    assert!(Arc::ptr_eq(a, e));
}

#[test]
fn testGetListeners() {
    let mut map = FirewallMap::new();
    let not_matching = MockMatcher::new(false);
    map.add(Some(not_matching.clone()), listeners(None));

    let matching = MockMatcher::new(true);
    let the_exception: Arc<dyn FirewallExceptionListener> =
        Arc::new(MockExceptionListener::default());
    let expected = listeners(Some(the_exception));
    map.add(Some(matching.clone()), expected.clone());

    let too_late = MockMatcher::new(true);
    map.add(Some(too_late.clone()), listeners(None));

    let actual = map.get_listeners(&request()).unwrap();
    assert_same_listeners(&actual, &expected);
    assert_eq!(
        (not_matching.calls(), matching.calls(), too_late.calls()),
        (1, 1, 0)
    );
}

#[test]
fn testGetListenersWithAnEntryHavingNoRequestMatcher() {
    let mut map = FirewallMap::new();
    let not_matching = MockMatcher::new(false);
    map.add(Some(not_matching.clone()), listeners(None));

    let the_exception: Arc<dyn FirewallExceptionListener> =
        Arc::new(MockExceptionListener::default());
    let expected = listeners(Some(the_exception));
    map.add(None, expected.clone());

    let too_late = MockMatcher::new(true);
    map.add(Some(too_late.clone()), listeners(None));

    let actual = map.get_listeners(&request()).unwrap();
    assert_same_listeners(&actual, &expected);
    assert_eq!((not_matching.calls(), too_late.calls()), (1, 0));
}

#[test]
fn testGetListenersWithNoMatchingEntry() {
    let mut map = FirewallMap::new();
    let not_matching = MockMatcher::new(false);
    map.add(Some(not_matching.clone()), listeners(None));

    let actual = map.get_listeners(&request()).unwrap();
    assert_eq!(actual.authentication.len(), 0);
    assert!(actual.exception.is_none());
    assert_eq!(not_matching.calls(), 1);
}

/// `createStub(AuthenticationEntryPointInterface::class)`: `start()` gives
/// `new RedirectResponse('/login')`.
struct LoginEntryPoint;

impl AuthenticationEntryPointInterface for LoginEntryPoint {
    fn start(&self, _: &RequestHandle, _: Option<&Error>) -> Result<Response, Throwable> {
        Ok(
            RedirectResponse::new("/login", 302, Vec::<(&str, &str)>::new())
                .unwrap()
                .into(),
        )
    }
}

#[test]
fn testExceptionListenerOfAnUnfinishedRequestIsRemovedOnReset() {
    let exception_listener = ExceptionListener::new(
        Arc::new(TokenStorage::new()),
        Arc::new(AuthenticationTrustResolver::default()),
        Arc::new(HttpUtils::default()),
        "main",
        ExceptionListenerOptions {
            authentication_entry_point: Some(Arc::new(LoginEntryPoint)),
            ..ExceptionListenerOptions::default()
        },
    );

    let map = MockMap::new(FirewallListeners {
        exception: Some(exception_listener),
        ..FirewallListeners::default()
    });

    let dispatcher = Arc::new(EventDispatcher::new());
    let firewall = Arc::new(Firewall::new(map));
    dispatcher.add_subscriber(firewall.clone()).unwrap();

    dispatcher
        .dispatch(&mut main_request_event(), Some(KernelEvents::REQUEST))
        .unwrap();
    firewall.reset();

    let mut event = ExceptionEvent::new(
        kernel(),
        request(),
        <dyn HttpKernelInterface>::MAIN_REQUEST,
        Arc::new(Error::new(
            Class::AccessDenied(Box::default()),
            "Access Denied.",
        )),
        false,
        None,
    );
    dispatcher
        .dispatch(&mut event, Some(KernelEvents::EXCEPTION))
        .unwrap();

    assert!(!event.has_response());
}
