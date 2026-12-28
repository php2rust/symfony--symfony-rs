//! Port of `Tests/SecurityTest.php`.
//!
//! The container and the locators are [`ServiceLocator`]s of PHP values
//! (`new Container()` with `set()`, and upstream's `createContainer()`).
//! The firewall map is a real `FirewallMap` whose context gives the
//! expected config, and counts its `get()` calls as the mock's
//! `expects($this->once())` does; the other mocks are small recording
//! implementations of their interfaces.
//!
//! Upstream: symfony/security-bundle Tests/SecurityTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::Security;
use php2rs_rustfony_security_bundle::security::{
    FirewallConfig, FirewallConfigOptions, FirewallContext, FirewallContextInterface,
    FirewallContextLocator, FirewallMap,
};
use php2rs_rustfony_security_bundle::services::object::ServiceObject;
use psr_container::ContainerInterface;
use rstest::rstest;
use symfony_dependency_injection::service_locator::{LocatorEntry, ServiceLocator};
use symfony_event_dispatcher::dependency_injection::{EventDispatcherObject, callable_of};
use symfony_event_dispatcher_contracts::{
    EventDispatcherInterface, EventObject, Throwable as DispatchError,
};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::authentication::token::{NullToken, TokenRef, UsernamePasswordToken};
use symfony_security_core::authorization::access_decision::AccessDecision;
use symfony_security_core::authorization::{
    AuthorizationCheckerInterface, GuestAuthorizationCheckerInterface,
    UserAuthorizationCheckerInterface,
};
use symfony_security_core::user::user_checker_interface::UserCheckerInterface;
use symfony_security_core::user::{InMemoryUser, UserRef};
use symfony_security_csrf::values::token_manager_value;
use symfony_security_csrf::{CsrfToken, CsrfTokenManagerInterface};
use symfony_security_http::authentication::{
    AuthenticatorInterface, AuthenticatorObject, UserAuthenticatorInterface,
};
use symfony_security_http::authenticator::passport::Passport;
use symfony_security_http::authenticator::passport::badge::{BadgeRef, UserBadge};
use symfony_security_http::event::LogoutEvent;
use symfony_security_http::event_listener::is_csrf_token_valid_attribute_listener;

const FIREWALL_MAP: &str = "Symfony\\Bundle\\SecurityBundle\\Security\\FirewallMap";

/// `new ServiceLocator([$id => static fn () => $service, ...])`, or `new
/// Container()` with each service `set()`.
fn locator(services: Vec<(&str, Value)>) -> ServiceLocator {
    ServiceLocator::new(
        services
            .into_iter()
            .map(|(id, service)| {
                (
                    id.to_owned(),
                    LocatorEntry::new(move |_| Ok(service.clone())),
                )
            })
            .collect(),
    )
}

/// The container of [`Security`].
fn container(services: Vec<(&str, Value)>) -> Arc<dyn ContainerInterface> {
    Arc::new(locator(services))
}

/// `createContainer($serviceId, $serviceObject)`.
fn create_container(service_id: &str, service: Value) -> Value {
    locator(vec![(service_id, service)]).into_value()
}

fn request() -> RequestHandle {
    Handle::new(Request::new(Parameters::default()).unwrap())
}

fn request_stack_value(stack: &RequestStack) -> Value {
    RequestStackObject::value(stack.clone())
}

fn user(name: &str, password: &str) -> UserRef {
    Arc::new(InMemoryUser::new(Some(name), Some(password), Vec::new(), true).unwrap())
}

fn token(user: UserRef, firewall_name: &str) -> TokenRef {
    Arc::new(UsernamePasswordToken::new(user, firewall_name, Vec::new()).unwrap())
}

/// `new TokenStorage()` with the token set, and its service value.
fn token_storage(token: TokenRef) -> (Arc<TokenStorage>, Value) {
    let storage = Arc::new(TokenStorage::new());
    storage.set_token(Some(token)).unwrap();
    let value = ServiceObject::value(
        "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorage",
        &[
            "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorageInterface",
        ],
        Arc::clone(&storage),
    );
    (storage, value)
}

/// The firewall map's one context, counting the `get()` calls.
struct Contexts {
    context: Arc<dyn FirewallContextInterface>,
    gets: AtomicUsize,
}

impl FirewallContextLocator for Contexts {
    fn get(&self, _: &str) -> Result<Arc<dyn FirewallContextInterface>, Throwable> {
        self.gets.fetch_add(1, Ordering::SeqCst);
        Ok(Arc::clone(&self.context))
    }
}

/// `createMock(FirewallMap::class)` whose `getFirewallConfig()` returns
/// the config: a map with one firewall for every request, or none.
fn firewall_map(config: Option<FirewallConfig>) -> (Arc<Contexts>, Value) {
    let has_config = config.is_some();
    let contexts = Arc::new(Contexts {
        context: Arc::new(FirewallContext::new(
            Vec::new(),
            None,
            None,
            config.map(Arc::new),
        )),
        gets: AtomicUsize::new(0),
    });
    let entries = if has_config {
        vec![("security.firewall.map.context.main".to_owned(), None)]
    } else {
        Vec::new()
    };
    let map = FirewallMap::new(
        Arc::clone(&contexts) as Arc<dyn FirewallContextLocator>,
        entries,
    );
    (
        contexts,
        ServiceObject::value(
            FIREWALL_MAP,
            &["Symfony\\Component\\Security\\Http\\FirewallMapInterface"],
            Arc::new(map),
        ),
    )
}

fn firewall_config(name: &str, user_checker: &str) -> FirewallConfig {
    FirewallConfig::new(name, user_checker, FirewallConfigOptions::default())
}

/// `expectException($class)` and `expectExceptionMessage($message)`.
fn assert_thrown(error: &Throwable, class: &str, message: &str) {
    let error = error
        .downcast_ref::<Error>()
        .unwrap_or_else(|| panic!("a security exception: {error}"));
    assert!(error.is_a(class), "{error}");
    assert!(error.message.contains(message), "{error}");
}

#[rstest]
fn testGetToken() {
    let token = token(user("foo", "bar"), "provider");
    let (_, storage) = token_storage(Arc::clone(&token));

    let security = Security::new(
        container(vec![("security.token_storage", storage)]),
        Vec::new(),
    );
    assert!(Arc::ptr_eq(&token, &security.get_token().unwrap().unwrap()));
}

#[rstest]
#[case::no_user(None)]
#[case::user(Some(user("nice_user", "foo")))]
fn testGetUser(#[case] user_in_token: Option<UserRef>) {
    let token = match &user_in_token {
        None => NullToken::new_ref(),
        Some(user) => token(Arc::clone(user), "main"),
    };
    let (_, storage) = token_storage(token);

    let security = Security::new(
        container(vec![("security.token_storage", storage)]),
        Vec::new(),
    );
    let actual = security.get_user().unwrap();
    match (&user_in_token, &actual) {
        (None, None) => {}
        (Some(expected), Some(actual)) => assert!(Arc::ptr_eq(expected, actual)),
        _ => panic!("expected {user_in_token:?}, got {actual:?}"),
    }
}

/// `createMock(AuthorizationCheckerInterface::class)` and
/// `createMock(UserAuthorizationCheckerInterface::class)`: the calls, and
/// what the callback does to the access decision.
/// One checker call: the user's identifier, the attribute, the subject
/// and whether an access decision was given.
type CheckerCall = (Option<String>, Value, Value, bool);

#[derive(Default)]
struct MockChecker {
    calls: Mutex<Vec<CheckerCall>>,
    decision: bool,
}

impl MockChecker {
    fn answer(
        &self,
        user: Option<&UserRef>,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> bool {
        let has_decision = access_decision.is_some();
        if let Some(access_decision) = access_decision {
            access_decision.is_granted = self.decision;
        }
        self.calls.lock().unwrap().push((
            user.map(|user| user.get_user_identifier()),
            attribute.clone(),
            subject.clone(),
            has_decision,
        ));
        self.decision
    }
}

impl AuthorizationCheckerInterface for MockChecker {
    fn is_granted(
        &self,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        Ok(self.answer(None, attribute, subject, access_decision))
    }
}

impl UserAuthorizationCheckerInterface for MockChecker {
    fn is_granted_for_user(
        &self,
        user: &UserRef,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        Ok(self.answer(Some(user), attribute, subject, access_decision))
    }
}

impl GuestAuthorizationCheckerInterface for MockChecker {
    fn is_granted_for_user_or_guest(
        &self,
        user: Option<&UserRef>,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        Ok(self.answer(user, attribute, subject, access_decision))
    }
}

fn authorization_checker(checker: &Arc<MockChecker>) -> Value {
    ServiceObject::value(
        "MockAuthorizationChecker",
        &["Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationCheckerInterface"],
        Arc::clone(checker) as Arc<dyn AuthorizationCheckerInterface>,
    )
}

fn user_authorization_checker(checker: &Arc<MockChecker>) -> Value {
    ServiceObject::value(
        "MockUserAuthorizationChecker",
        &["Symfony\\Component\\Security\\Core\\Authorization\\UserAuthorizationCheckerInterface"],
        Arc::clone(checker) as Arc<dyn UserAuthorizationCheckerInterface>,
    )
}

#[rstest]
fn testIsGranted() {
    let authorization_checker_mock = Arc::new(MockChecker {
        decision: true,
        ..MockChecker::default()
    });

    let security = Security::new(
        container(vec![(
            "security.authorization_checker",
            authorization_checker(&authorization_checker_mock),
        )]),
        Vec::new(),
    );
    assert!(
        security
            .is_granted_with(
                &Value::from("SOME_ATTRIBUTE"),
                &Value::from("SOME_SUBJECT"),
                None
            )
            .unwrap()
    );
    assert_eq!(
        vec![(
            None,
            Value::from("SOME_ATTRIBUTE"),
            Value::from("SOME_SUBJECT"),
            false
        )],
        *authorization_checker_mock.calls.lock().unwrap()
    );
}

#[rstest]
fn testAccessDecision() {
    let authorization_checker_mock = Arc::new(MockChecker {
        decision: true,
        ..MockChecker::default()
    });

    let security = Security::new(
        container(vec![(
            "security.authorization_checker",
            authorization_checker(&authorization_checker_mock),
        )]),
        Vec::new(),
    );
    let access_decision = security
        .get_access_decision(&Value::from("SOME_ATTRIBUTE"), &Value::from("SOME_SUBJECT"))
        .unwrap();

    assert_eq!(
        vec![(
            None,
            Value::from("SOME_ATTRIBUTE"),
            Value::from("SOME_SUBJECT"),
            true
        )],
        *authorization_checker_mock.calls.lock().unwrap()
    );
    assert!(access_decision.is_granted);
}

#[rstest]
fn testAccessDecisionForUser() {
    let user = user("test_user", "password");
    let user_authorization_checker_mock = Arc::new(MockChecker::default());

    let security = Security::new(
        container(vec![(
            "security.user_authorization_checker",
            user_authorization_checker(&user_authorization_checker_mock),
        )]),
        Vec::new(),
    );
    let access_decision = security
        .get_access_decision_for_user(
            &user,
            &Value::from("SOME_ATTRIBUTE"),
            &Value::from("SOME_SUBJECT"),
        )
        .unwrap();

    assert_eq!(
        vec![(
            Some("test_user".to_owned()),
            Value::from("SOME_ATTRIBUTE"),
            Value::from("SOME_SUBJECT"),
            true
        )],
        *user_authorization_checker_mock.calls.lock().unwrap()
    );
    assert!(!access_decision.is_granted);
}

#[test]
fn testAccessDecisionForGuest() {
    let user_authorization_checker = Arc::new(MockChecker::default());

    let security = Security::new(
        container(vec![(
            "security.user_authorization_checker",
            ServiceObject::value(
                "MockGuestAuthorizationChecker",
                &[
                    "Symfony\\Component\\Security\\Core\\Authorization\\GuestAuthorizationCheckerInterface",
                ],
                Arc::clone(&user_authorization_checker)
                    as Arc<dyn GuestAuthorizationCheckerInterface>,
            ),
        )]),
        Vec::new(),
    );
    let access_decision = security
        .get_access_decision_for_user(
            None,
            &Value::from("SOME_ATTRIBUTE"),
            &Value::from("SOME_SUBJECT"),
        )
        .unwrap();

    assert_eq!(
        vec![(
            None,
            Value::from("SOME_ATTRIBUTE"),
            Value::from("SOME_SUBJECT"),
            true
        )],
        *user_authorization_checker.calls.lock().unwrap()
    );
    assert!(!access_decision.is_granted);
}

#[rstest]
#[case::no_config(None)]
#[case::config(Some(firewall_config("main", "acme_user_checker")))]
fn testGetFirewallConfig(#[case] expected_firewall_config: Option<FirewallConfig>) {
    let request = request();
    let expected_name = expected_firewall_config
        .as_ref()
        .map(|config| config.get_name().to_owned());
    let (contexts, firewall_map) = firewall_map(expected_firewall_config);

    let security = Security::new(
        container(vec![("security.firewall.map", firewall_map)]),
        Vec::new(),
    );
    let actual = security.get_firewall_config(&request).unwrap();
    assert_eq!(
        expected_name,
        actual.map(|config| config.get_name().to_owned())
    );
    assert!(contexts.gets.load(Ordering::SeqCst) <= 1);
}

/// `createStub(AuthenticatorInterface::class)`.
struct StubAuthenticator;

impl AuthenticatorInterface for StubAuthenticator {
    fn class(&self) -> &'static str {
        "StubAuthenticator"
    }

    fn supports(&self, _: &RequestHandle) -> Result<Option<bool>, Throwable> {
        Ok(Some(false))
    }

    fn authenticate(&self, _: &RequestHandle) -> Result<Passport, Throwable> {
        Err(Arc::new(Error::php("LogicException", "stub")))
    }

    fn create_token(&self, _: &mut Passport, _: &str) -> Result<TokenRef, Throwable> {
        Err(Arc::new(Error::php("LogicException", "stub")))
    }

    fn on_authentication_success(
        &self,
        _: &RequestHandle,
        _: &TokenRef,
        _: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        Ok(None)
    }

    fn on_authentication_failure(
        &self,
        _: &RequestHandle,
        _: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        Ok(None)
    }
}

/// `createMock(UserCheckerInterface::class)`: the users of the
/// `checkPreAuth()` calls.
#[derive(Default)]
struct MockUserChecker {
    pre_auth: Mutex<Vec<UserRef>>,
}

impl UserCheckerInterface for MockUserChecker {
    fn check_pre_auth(&self, user: &UserRef) -> Result<(), Error> {
        self.pre_auth.lock().unwrap().push(Arc::clone(user));
        Ok(())
    }

    fn check_post_auth(&self, _: &UserRef, _: Option<&TokenRef>) -> Result<(), Error> {
        Ok(())
    }
}

/// One `authenticateUser()` call.
struct AuthenticateUserCall {
    user: UserRef,
    authenticator: Arc<dyn AuthenticatorInterface>,
    request: RequestHandle,
    badges: Vec<BadgeRef>,
    attributes: PhpArray,
}

/// `createMock(UserAuthenticatorInterface::class)`.
#[derive(Default)]
struct MockUserAuthenticator {
    calls: Mutex<Vec<AuthenticateUserCall>>,
    response: Option<ResponseHandle>,
}

impl UserAuthenticatorInterface for MockUserAuthenticator {
    fn authenticate_user(
        &self,
        user: UserRef,
        authenticator: &Arc<dyn AuthenticatorInterface>,
        request: &RequestHandle,
        badges: Vec<BadgeRef>,
        attributes: PhpArray,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        self.calls.lock().unwrap().push(AuthenticateUserCall {
            user,
            authenticator: Arc::clone(authenticator),
            request: request.clone(),
            badges,
            attributes,
        });
        Ok(self.response.clone())
    }
}

/// The services of the login tests.
struct LoginFixture {
    request: RequestHandle,
    authenticator: Arc<dyn AuthenticatorInterface>,
    user: UserRef,
    user_checker: Arc<MockUserChecker>,
    user_authenticator: Arc<MockUserAuthenticator>,
    contexts: Arc<Contexts>,
    container: Arc<dyn ContainerInterface>,
}

fn login_fixture(response: Option<ResponseHandle>) -> LoginFixture {
    let request = request();
    let authenticator: Arc<dyn AuthenticatorInterface> = Arc::new(StubAuthenticator);
    let request_stack = RequestStack::default();
    request_stack.push(request.clone());
    let (contexts, firewall_map) = firewall_map(Some(firewall_config("main", "main")));
    let user_authenticator = Arc::new(MockUserAuthenticator {
        response,
        ..MockUserAuthenticator::default()
    });
    let user = user("John", "password");
    let user_checker = Arc::new(MockUserChecker::default());

    let container = container(vec![
        ("request_stack", request_stack_value(&request_stack)),
        ("security.firewall.map", firewall_map),
        (
            "security.authenticator.managers_locator",
            create_container(
                "main",
                ServiceObject::value(
                    "MockUserAuthenticator",
                    &[
                        "Symfony\\Component\\Security\\Http\\Authentication\\UserAuthenticatorInterface",
                    ],
                    Arc::clone(&user_authenticator) as Arc<dyn UserAuthenticatorInterface>,
                ),
            ),
        ),
        (
            "security.user_checker_locator",
            create_container(
                "main",
                ServiceObject::value(
                    "MockUserChecker",
                    &["Symfony\\Component\\Security\\Core\\User\\UserCheckerInterface"],
                    Arc::clone(&user_checker) as Arc<dyn UserCheckerInterface>,
                ),
            ),
        ),
    ]);

    LoginFixture {
        request,
        authenticator,
        user,
        user_checker,
        user_authenticator,
        contexts,
        container,
    }
}

/// `createMock(ServiceProviderInterface::class)` whose
/// `getProvidedServices()` lists the ids and whose `get()` returns the
/// authenticator.
fn authenticator_locator(
    ids: &[&str],
    authenticator: &Arc<dyn AuthenticatorInterface>,
) -> Arc<ServiceLocator> {
    let authenticator = AuthenticatorObject::value(authenticator);
    Arc::new(locator(
        ids.iter().map(|id| (*id, authenticator.clone())).collect(),
    ))
}

#[rstest]
fn testLogin() {
    let fixture = login_fixture(None);
    let badge: BadgeRef = Arc::new(UserBadge::new("foo", None, None, None).unwrap());

    let firewall_authenticator_locator = authenticator_locator(
        &[
            "security.authenticator.custom.dev",
            "security.authenticator.remember_me.main",
        ],
        &fixture.authenticator,
    );

    let security = Security::new(
        fixture.container,
        vec![("main".to_owned(), firewall_authenticator_locator)],
    );

    security
        .login(
            &fixture.user,
            None,
            None,
            vec![Arc::clone(&badge)],
            php_array! { "foo" => "bar" },
        )
        .unwrap();

    assert_eq!(1, fixture.contexts.gets.load(Ordering::SeqCst));
    let pre_auth = fixture.user_checker.pre_auth.lock().unwrap();
    assert_eq!(1, pre_auth.len());
    assert!(Arc::ptr_eq(&fixture.user, &pre_auth[0]));
    let calls = fixture.user_authenticator.calls.lock().unwrap();
    assert_eq!(1, calls.len());
    let call = &calls[0];
    assert!(Arc::ptr_eq(&fixture.user, &call.user));
    assert!(Arc::ptr_eq(&fixture.authenticator, &call.authenticator));
    assert!(call.request.same(&fixture.request));
    assert_eq!(1, call.badges.len());
    assert!(Arc::ptr_eq(&badge, &call.badges[0]));
    assert_eq!(php_array! { "foo" => "bar" }, call.attributes);
}

#[rstest]
fn testLoginReturnsAuthenticatorResponse() {
    let fixture = login_fixture(Some(Handle::new(
        Response::new(
            Some("authenticator response"),
            200,
            ResponseHeaderBag::new(Vec::<(&str, &str)>::new()).unwrap(),
        )
        .unwrap(),
    )));

    let firewall_authenticator_locator = authenticator_locator(
        &["security.authenticator.custom.dev"],
        &fixture.authenticator,
    );

    let security = Security::new(
        fixture.container,
        vec![("main".to_owned(), firewall_authenticator_locator)],
    );

    let response = security
        .login(&fixture.user, None, None, Vec::new(), PhpArray::new())
        .unwrap()
        .expect("a response");

    assert_eq!(
        "authenticator response",
        response
            .with(|r| r.get_content().cloned())
            .unwrap()
            .to_string_lossy()
    );
    assert_eq!(1, fixture.user_checker.pre_auth.lock().unwrap().len());
    let calls = fixture.user_authenticator.calls.lock().unwrap();
    assert_eq!(1, calls.len());
    assert!(Arc::ptr_eq(&fixture.user, &calls[0].user));
    assert!(Arc::ptr_eq(&fixture.authenticator, &calls[0].authenticator));
    assert!(calls[0].request.same(&fixture.request));
}

#[rstest]
fn testLoginWithoutAuthenticatorThrows() {
    let request = request();
    let request_stack = RequestStack::default();
    request_stack.push(request);
    let (_, firewall_map) = firewall_map(Some(firewall_config("main", "main")));
    let user = user("John", "password");
    let user_checker: Arc<dyn UserCheckerInterface> = Arc::new(MockUserChecker::default());

    let container = container(vec![
        ("request_stack", request_stack_value(&request_stack)),
        ("security.firewall.map", firewall_map),
        (
            "security.user_checker",
            ServiceObject::value("StubUserChecker", &[], user_checker),
        ),
    ]);

    // `['main' => null]`: `isset()` is false for a null authenticator
    // locator, as for none.
    let security = Security::new(container, Vec::new());

    let error = security
        .login(&user, None, None, Vec::new(), PhpArray::new())
        .unwrap_err();
    assert_thrown(
        &error,
        "\\LogicException",
        "No authenticators found for firewall \"main\".",
    );
}

#[rstest]
fn testLoginWithoutRequestContext() {
    let request_stack = RequestStack::default();
    let user = user("John", "password");

    let container = container(vec![("request_stack", request_stack_value(&request_stack))]);

    let security = Security::new(container, Vec::new());

    let error = security
        .login(&user, None, None, Vec::new(), PhpArray::new())
        .unwrap_err();
    assert_thrown(
        &error,
        "\\LogicException",
        "Unable to login without a request context.",
    );
}

#[rstest]
fn testLoginFailsWhenTooManyAuthenticatorsFound() {
    let fixture = login_fixture(None);

    let firewall_authenticator_locator = authenticator_locator(
        &[
            "security.authenticator.custom.main",
            "security.authenticator.other.main",
        ],
        &fixture.authenticator,
    );

    let security = Security::new(
        fixture.container,
        vec![("main".to_owned(), firewall_authenticator_locator)],
    );

    let error = security
        .login(&fixture.user, None, None, Vec::new(), PhpArray::new())
        .unwrap_err();
    assert_thrown(
        &error,
        "\\LogicException",
        "Too many authenticators were found for the current firewall \"main\". You must provide an instance of \"Symfony\\Component\\Security\\Http\\Authenticator\\AuthenticatorInterface\" to login programmatically. The available authenticators for the firewall \"main\" are \"security.authenticator.custom.main\" ,\"security.authenticator.other.main",
    );
}

/// `createMock(EventDispatcherInterface::class)`: the dispatched logout
/// events' requests and tokens; sets the response when given one.
#[derive(Default)]
struct MockDispatcher {
    events: Mutex<Vec<(RequestHandle, Option<TokenRef>)>>,
    response: Option<ResponseHandle>,
}

impl EventDispatcherInterface for MockDispatcher {
    fn dispatch(
        &self,
        event: &mut dyn EventObject,
        _event_name: Option<&str>,
    ) -> Result<(), DispatchError> {
        let event = event.downcast_mut::<LogoutEvent>().expect("a LogoutEvent");
        self.events
            .lock()
            .unwrap()
            .push((event.get_request().clone(), event.get_token().cloned()));
        if let Some(response) = &self.response {
            event.set_response(response.clone());
        }
        Ok(())
    }
}

/// The services of the logout tests: the request (with `query`), its
/// stack and a token storage with a logged-in user.
struct LogoutFixture {
    request: RequestHandle,
    token: TokenRef,
    token_storage: Arc<TokenStorage>,
    services: Vec<(&'static str, Value)>,
}

fn logout_fixture(query: PhpArray) -> LogoutFixture {
    let parameters = Parameters {
        query,
        ..Parameters::default()
    };
    let request = Handle::new(Request::new(parameters).unwrap());
    let request_stack = RequestStack::default();
    request_stack.push(request.clone());

    let token = token(user("foo", "bar"), "main");
    let (token_storage, token_storage_value) = token_storage(Arc::clone(&token));

    LogoutFixture {
        request,
        token,
        token_storage,
        services: vec![
            ("request_stack", request_stack_value(&request_stack)),
            ("security.token_storage", token_storage_value),
        ],
    }
}

fn event_dispatcher_locator(dispatcher: &Arc<MockDispatcher>) -> Value {
    create_container(
        "my_firewall",
        EventDispatcherObject::new(Arc::clone(dispatcher) as Arc<dyn EventDispatcherInterface>)
            .into_value(),
    )
}

fn assert_dispatched_once(dispatcher: &MockDispatcher, fixture: &LogoutFixture) {
    let events = dispatcher.events.lock().unwrap();
    assert_eq!(1, events.len());
    assert!(events[0].0.same(&fixture.request));
    assert!(Arc::ptr_eq(
        &fixture.token,
        events[0].1.as_ref().expect("a token")
    ));
}

fn custom_response() -> ResponseHandle {
    Handle::new(
        Response::new(
            Some("a custom response"),
            200,
            ResponseHeaderBag::new(Vec::<(&str, &str)>::new()).unwrap(),
        )
        .unwrap(),
    )
}

fn content(response: &ResponseHandle) -> String {
    response
        .with(|r| r.get_content().cloned())
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

#[rstest]
fn testLogout() {
    let mut fixture = logout_fixture(PhpArray::new());
    let event_dispatcher = Arc::new(MockDispatcher::default());
    let (contexts, firewall_map) =
        firewall_map(Some(firewall_config("my_firewall", "user_checker")));

    fixture.services.extend([
        ("security.firewall.map", firewall_map),
        (
            "security.firewall.event_dispatcher_locator",
            event_dispatcher_locator(&event_dispatcher),
        ),
    ]);
    let security = Security::new(container(fixture.services.clone()), Vec::new());
    security.logout(false).unwrap();

    assert_dispatched_once(&event_dispatcher, &fixture);
    assert_eq!(1, contexts.gets.load(Ordering::SeqCst));
    assert!(fixture.token_storage.get_token().unwrap().is_none());
}

#[rstest]
fn testLogoutWithoutFirewall() {
    let mut fixture = logout_fixture(PhpArray::new());
    let (_, firewall_map) = firewall_map(None);

    fixture
        .services
        .push(("security.firewall.map", firewall_map));

    let security = Security::new(container(fixture.services.clone()), Vec::new());
    let error = security.logout(false).unwrap_err();
    assert_thrown(
        &error,
        "Symfony\\Component\\Security\\Core\\Exception\\LogicException",
        "",
    );
}

#[rstest]
fn testLogoutWithResponse() {
    let mut fixture = logout_fixture(PhpArray::new());
    let event_dispatcher = Arc::new(MockDispatcher {
        response: Some(custom_response()),
        ..MockDispatcher::default()
    });
    let (_, firewall_map) = firewall_map(Some(firewall_config("my_firewall", "user_checker")));

    fixture.services.extend([
        ("security.firewall.map", firewall_map),
        (
            "security.firewall.event_dispatcher_locator",
            event_dispatcher_locator(&event_dispatcher),
        ),
    ]);
    let security = Security::new(container(fixture.services.clone()), Vec::new());
    let response = security.logout(false).unwrap().expect("a response");

    assert_dispatched_once(&event_dispatcher, &fixture);
    assert_eq!("a custom response", content(&response));
    assert!(fixture.token_storage.get_token().unwrap().is_none());
}

/// `createMock(CsrfTokenManagerInterface::class)`: the checked tokens.
#[derive(Debug, Default)]
struct MockCsrfTokenManager {
    checked: Mutex<Vec<CsrfToken>>,
}

impl CsrfTokenManagerInterface for MockCsrfTokenManager {
    fn get_token(&self, token_id: &str) -> Result<CsrfToken, symfony_security_csrf::Error> {
        Ok(CsrfToken::new(token_id, None))
    }

    fn refresh_token(&self, token_id: &str) -> Result<CsrfToken, symfony_security_csrf::Error> {
        Ok(CsrfToken::new(token_id, None))
    }

    fn remove_token(&self, _: &str) -> Result<Option<String>, symfony_security_csrf::Error> {
        Ok(None)
    }

    fn is_token_valid(&self, token: &CsrfToken) -> Result<bool, symfony_security_csrf::Error> {
        self.checked.lock().unwrap().push(token.clone());
        Ok(true)
    }
}

#[rstest]
fn testLogoutWithValidCsrf() {
    let mut fixture = logout_fixture(php_array! { "_csrf_token" => "dummytoken" });
    let event_dispatcher = Arc::new(MockDispatcher {
        response: Some(custom_response()),
        ..MockDispatcher::default()
    });
    let (_, firewall_map) = firewall_map(Some(FirewallConfig::new(
        "my_firewall",
        "user_checker",
        FirewallConfigOptions {
            logout: Some(php_array! {
                "csrf_parameter" => "_csrf_token",
                "csrf_token_id" => "logout",
            }),
            ..FirewallConfigOptions::default()
        },
    )));
    let csrf_token_manager = Arc::new(MockCsrfTokenManager::default());

    fixture.services.extend([
        ("security.firewall.map", firewall_map),
        (
            "security.firewall.event_dispatcher_locator",
            event_dispatcher_locator(&event_dispatcher),
        ),
        (
            "security.csrf.token_manager",
            token_manager_value(Arc::clone(&csrf_token_manager) as _),
        ),
    ]);
    let security = Security::new(container(fixture.services.clone()), Vec::new());
    let response = security.logout(true).unwrap().expect("a response");

    assert_eq!(
        vec![CsrfToken::new("logout", Some("dummytoken"))],
        *csrf_token_manager.checked.lock().unwrap()
    );
    assert_dispatched_once(&event_dispatcher, &fixture);
    assert_eq!("a custom response", content(&response));
    assert!(fixture.token_storage.get_token().unwrap().is_none());
}

#[rstest]
fn testLogoutWithoutRequestContext() {
    let request_stack = RequestStack::default();

    let container = container(vec![("request_stack", request_stack_value(&request_stack))]);

    let security = Security::new(container, Vec::new());

    let error = security.logout(true).unwrap_err();
    assert_thrown(
        &error,
        "\\LogicException",
        "Unable to logout without a request context.",
    );
}

#[test]
fn the_container_makes_the_csrf_attribute_listener() {
    let class = is_csrf_token_valid_attribute_listener::IS_CSRF_TOKEN_VALID_ATTRIBUTE_LISTENER;
    let registry = php2rs_rustfony_security_bundle::run_time_classes();
    let metadata = registry.class(class).unwrap();
    let constructor = metadata.constructor.as_ref().unwrap();
    let manager = token_manager_value(Arc::new(MockCsrfTokenManager::default()));

    let listener = constructor.call(&php_array![manager]).unwrap();
    assert_eq!(class, callable_of(&listener).unwrap().class());

    let error = constructor.call(&php_array![1]).unwrap_err();
    assert_eq!("TypeError", error.class());
}
