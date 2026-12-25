//! Port of `Tests/Debug/TraceableFirewallListenerTest.php`.
//!
//! The mocked `FirewallMap` is a real one whose only context, matching
//! every request, has no config and the listener.
//! In `testOnKernelRequestRecordsAuthenticatorsInfo`, the token the
//! supporting authenticator creates is a `UsernamePasswordToken` (upstream:
//! an anonymous `AbstractToken`); the test only reads the authenticators'
//! info.
//!
//! Upstream: symfony/security-bundle Tests/Debug/TraceableFirewallListenerTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::{Handle, Value};
use symfony_event_dispatcher::EventDispatcher;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_security_bundle::debug::TraceableFirewallListener;
use symfony_security_bundle::event_listener::firewall_listener::Map;
use symfony_security_bundle::security::{
    FirewallContext, FirewallContextInterface, FirewallContextLocator, FirewallMap,
    LazyFirewallContext,
};
use symfony_security_core::Error;
use symfony_security_core::authentication::token::storage::{
    TokenStorage, TokenStorageInterface as _,
};
use symfony_security_core::authentication::token::{TokenRef, UsernamePasswordToken};
use symfony_security_core::user::InMemoryUser;
use symfony_security_http::authentication::{
    AuthenticatorInterface, AuthenticatorManager, AuthenticatorObject, ExposeSecurityLevel,
};
use symfony_security_http::authenticator::debug::{
    TraceableAuthenticator, TraceableAuthenticatorManagerListener,
};
use symfony_security_http::authenticator::passport::Passport;
use symfony_security_http::authenticator::passport::badge::UserBadge;
use symfony_security_http::firewall::{AuthenticatorManagerListener, FirewallListenerInterface};
use symfony_security_http::logout::LogoutUrlGenerator;

/// `new class extends AbstractListener`.
#[derive(Default)]
struct CountingListener {
    call_count: AtomicUsize,
}

impl FirewallListenerInterface for CountingListener {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Security\\Http\\Firewall\\AbstractListener@anonymous"
    }

    fn supports(&self, _: &RequestHandle) -> Result<Option<bool>, Throwable> {
        Ok(Some(true))
    }

    fn authenticate(&self, _: &mut RequestEvent) -> Result<(), Throwable> {
        self.call_count.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

/// `createStub(HttpKernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        unreachable!()
    }
}

/// The context of every request.
struct Contexts(Arc<dyn FirewallContextInterface>);

impl FirewallContextLocator for Contexts {
    fn get(&self, _: &str) -> Result<Arc<dyn FirewallContextInterface>, Throwable> {
        Ok(Arc::clone(&self.0))
    }
}

#[test]
fn testOnKernelRequestRecordsListeners() {
    let request = Handle::new(Request::new(Parameters::default()).unwrap());
    let mut event = RequestEvent::new(
        Arc::new(StubKernel),
        request,
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
    );
    event.set_response(Handle::new(Response::default()));
    let listener = Arc::new(CountingListener::default());
    let context = FirewallContext::new(vec![listener.clone()], None, None, None);
    let firewall_map = Arc::new(FirewallMap::new(
        Arc::new(Contexts(Arc::new(context))),
        vec![("security.firewall.map.context.main".to_owned(), None)],
    ));

    let firewall = TraceableFirewallListener::new(
        Map::Bundle(firewall_map),
        Arc::new(EventDispatcher::new()),
        Arc::new(LogoutUrlGenerator::new(None, None, None)),
    );
    firewall.configure_logout_url_generator(&event).unwrap();
    firewall.on_kernel_request(&mut event).unwrap();

    let listeners = firewall.get_wrapped_listeners();
    assert_eq!(1, listeners.len());
    assert_eq!(listener.class(), listeners[0].stub);
    assert_eq!(1, listener.call_count.load(Ordering::SeqCst));
}

/// `createMock(DummyAuthenticator::class)`: supports the request or not;
/// counts the calls the test expects once.
struct DummyAuthenticator {
    supports: bool,
    response: Option<ResponseHandle>,
    supports_calls: AtomicUsize,
    authenticate_calls: AtomicUsize,
    success_calls: AtomicUsize,
    create_token_calls: AtomicUsize,
}

impl DummyAuthenticator {
    fn new(supports: bool, response: Option<ResponseHandle>) -> Self {
        Self {
            supports,
            response,
            supports_calls: AtomicUsize::new(0),
            authenticate_calls: AtomicUsize::new(0),
            success_calls: AtomicUsize::new(0),
            create_token_calls: AtomicUsize::new(0),
        }
    }
}

impl AuthenticatorInterface for DummyAuthenticator {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\SecurityBundle\\Tests\\Debug\\DummyAuthenticator"
    }

    fn supports(&self, _: &RequestHandle) -> Result<Option<bool>, Throwable> {
        self.supports_calls.fetch_add(1, Ordering::SeqCst);
        Ok(Some(self.supports))
    }

    fn authenticate(&self, _: &RequestHandle) -> Result<Passport, Throwable> {
        self.authenticate_calls.fetch_add(1, Ordering::SeqCst);
        let badge = UserBadge::with_loader("robin", |_, _| Ok(None))
            .map_err(|e| Arc::new(e) as Throwable)?;
        Ok(Passport::self_validating(badge, Vec::new()))
    }

    fn create_token(&self, _: &mut Passport, firewall_name: &str) -> Result<TokenRef, Throwable> {
        self.create_token_calls.fetch_add(1, Ordering::SeqCst);
        let user = Arc::new(InMemoryUser::new(Some("robin"), None, Vec::new(), true).unwrap());
        Ok(Arc::new(
            UsernamePasswordToken::new(user, firewall_name, Vec::new()).unwrap(),
        ))
    }

    fn on_authentication_success(
        &self,
        _: &RequestHandle,
        _: &TokenRef,
        _: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        self.success_calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.response.clone())
    }

    fn on_authentication_failure(
        &self,
        _: &RequestHandle,
        _: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        Ok(None)
    }

    fn is_interactive(&self) -> bool {
        false
    }
}

#[test]
fn testOnKernelRequestRecordsAuthenticatorsInfo() {
    let request = Handle::new(Request::new(Parameters::default()).unwrap());

    let mut event = RequestEvent::new(
        Arc::new(StubKernel),
        request,
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
    );
    let response = Handle::new(Response::default());
    event.set_response(response.clone());

    let supporting_authenticator = Arc::new(DummyAuthenticator::new(true, Some(response)));
    let not_supporting_authenticator = Arc::new(DummyAuthenticator::new(false, None));

    let dispatcher = Arc::new(EventDispatcher::new());
    let traceable = |authenticator: &Arc<DummyAuthenticator>| -> Value {
        AuthenticatorObject::value(
            &(Arc::new(TraceableAuthenticator::new(
                Arc::clone(authenticator) as Arc<dyn AuthenticatorInterface>
            )) as Arc<dyn AuthenticatorInterface>),
        )
    };
    let authenticator_manager = Arc::new(AuthenticatorManager::new(
        vec![
            traceable(&not_supporting_authenticator),
            traceable(&supporting_authenticator),
        ],
        Arc::new(TokenStorage::new()),
        dispatcher.clone(),
        "main",
        None,
        ExposeSecurityLevel::None,
        Vec::new(),
    ));

    let listener = Arc::new(TraceableAuthenticatorManagerListener::new(Arc::new(
        AuthenticatorManagerListener::new(authenticator_manager),
    )));
    let context = FirewallContext::new(vec![listener], None, None, None);
    let firewall_map = Arc::new(FirewallMap::new(
        Arc::new(Contexts(Arc::new(context))),
        vec![("security.firewall.map.context.main".to_owned(), None)],
    ));

    let firewall = TraceableFirewallListener::new(
        Map::Bundle(firewall_map),
        dispatcher,
        Arc::new(LogoutUrlGenerator::new(None, None, None)),
    );
    firewall.configure_logout_url_generator(&event).unwrap();
    firewall.on_kernel_request(&mut event).unwrap();

    let authenticators_info = firewall.get_authenticators_info();
    assert_eq!(2, authenticators_info.len());

    assert_eq!(Some(false), authenticators_info[0].supports);
    assert!(authenticators_info[0].stub.contains("DummyAuthenticator"));

    assert_eq!(Some(true), authenticators_info[1].supports);
    assert!(authenticators_info[1].stub.contains("DummyAuthenticator"));

    assert_eq!(
        1,
        supporting_authenticator
            .authenticate_calls
            .load(Ordering::SeqCst)
    );
    assert_eq!(
        1,
        supporting_authenticator
            .success_calls
            .load(Ordering::SeqCst)
    );
    assert_eq!(
        1,
        supporting_authenticator
            .create_token_calls
            .load(Ordering::SeqCst)
    );
    assert_eq!(
        1,
        not_supporting_authenticator
            .supports_calls
            .load(Ordering::SeqCst)
    );
}

/// `new class($supports) extends AbstractListener`: counts its calls, or
/// throws an `AccessDeniedException`.
struct LazyListener {
    supports: Option<bool>,
    denies: bool,
    calls: AtomicUsize,
}

impl FirewallListenerInterface for LazyListener {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Security\\Http\\Firewall\\AbstractListener@anonymous"
    }

    fn supports(&self, _: &RequestHandle) -> Result<Option<bool>, Throwable> {
        Ok(self.supports)
    }

    fn authenticate(&self, _: &mut RequestEvent) -> Result<(), Throwable> {
        if self.denies {
            return Err(Arc::new(Error::access_denied("Access Denied.")));
        }
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

/// The listener, its lazy context, the token storage of the context, the
/// traceable firewall and a main request event.
struct Lazy {
    listener: Arc<dyn FirewallListenerInterface>,
    context: Arc<LazyFirewallContext>,
    token_storage: Arc<TokenStorage>,
    firewall: TraceableFirewallListener,
    event: RequestEvent,
}

impl Lazy {
    fn new(listener: Arc<LazyListener>) -> Self {
        let token_storage = Arc::new(TokenStorage::new());
        let context = LazyFirewallContext::new(
            vec![listener.clone()],
            None,
            None,
            None,
            token_storage.clone(),
        );
        let firewall_map = Arc::new(FirewallMap::new(
            Arc::new(Contexts(context.clone())),
            vec![("security.firewall.map.context.main".to_owned(), None)],
        ));
        Self {
            listener,
            context,
            token_storage,
            firewall: TraceableFirewallListener::new(
                Map::Bundle(firewall_map),
                Arc::new(EventDispatcher::new()),
                Arc::new(LogoutUrlGenerator::new(None, None, None)),
            ),
            event: RequestEvent::new(
                Arc::new(StubKernel),
                Handle::new(Request::new(Parameters::default()).unwrap()),
                Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
            ),
        }
    }

    /// `assertSame([$listener], $context->listeners)`.
    fn assert_own_listener(&self) {
        let listeners = self.context.parent().get_listeners().unwrap();
        assert_eq!(1, listeners.len());
        assert!(Arc::ptr_eq(&self.listener, &listeners[0]));
    }
}

fn assert_listeners_of_a_lazy_context_are_wrapped_once(supports: Option<bool>) {
    let listener = Arc::new(LazyListener {
        supports,
        denies: false,
        calls: AtomicUsize::new(0),
    });
    let mut lazy = Lazy::new(Arc::clone(&listener));

    for i in 1..=2 {
        lazy.firewall.reset().unwrap();
        lazy.firewall.on_kernel_request(&mut lazy.event).unwrap();
        lazy.token_storage.get_token().unwrap();

        lazy.assert_own_listener();
        let listeners = lazy.firewall.get_wrapped_listeners();
        assert_eq!(1, listeners.len());
        assert_eq!(listener.class(), listeners[0].stub);
        assert_eq!(i, listener.calls.load(Ordering::SeqCst));
    }
}

#[test]
fn testOnKernelRequestDoesNotWrapTheListenersOfALazyContextTwice() {
    assert_listeners_of_a_lazy_context_are_wrapped_once(Some(true));
}

#[test]
fn testOnKernelRequestDoesNotWrapTheDeferredListenersOfALazyContextTwice() {
    assert_listeners_of_a_lazy_context_are_wrapped_once(None);
}

#[test]
fn testOnKernelRequestPutsTheListenersOfALazyContextBackWhenOneThrows() {
    let mut lazy = Lazy::new(Arc::new(LazyListener {
        supports: Some(true),
        denies: true,
        calls: AtomicUsize::new(0),
    }));

    let error = lazy
        .firewall
        .on_kernel_request(&mut lazy.event)
        .unwrap_err();
    let error = error.downcast_ref::<Error>().unwrap();
    assert_eq!(
        "Access Denied.",
        error.to_thrown().message.to_string_lossy()
    );

    lazy.assert_own_listener();
}
