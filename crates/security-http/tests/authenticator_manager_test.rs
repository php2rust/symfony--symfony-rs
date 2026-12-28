//! Port of `Tests/Authentication/AuthenticatorManagerTest.php`.
//!
//! Upstream: symfony/security-http Tests/Authentication/AuthenticatorManagerTest.php Tests/Fixtures/DummySupportsAuthenticator.php

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Handle, PhpArray, Value};
use php2rs_rustfony_security_http::authentication::{
    AuthenticatorInterface, AuthenticatorManager, AuthenticatorManagerInterface,
    AuthenticatorObject, ExposeSecurityLevel, UserAuthenticatorInterface,
};
use php2rs_rustfony_security_http::authenticator::debug::TraceableAuthenticator;
use php2rs_rustfony_security_http::authenticator::passport::Passport;
use php2rs_rustfony_security_http::authenticator::passport::badge::{
    BadgeRef, CsrfTokenBadge, UserBadge,
};
use php2rs_rustfony_security_http::authenticator::passport::credentials::PasswordCredentials;
use php2rs_rustfony_security_http::event::{AuthenticationTokenCreatedEvent, CheckPassportEvent};
use php2rs_rustfony_security_http::event_listener::UserCheckerListener;
use psr_log::{Context, ContextValue, LogLevel, LoggerInterface};
use rstest::{fixture, rstest};
use symfony_deprecation_contracts::collect;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface, Listener};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable, instance_of, message_of};
use symfony_security_core::Error;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::authentication::token::{TokenRef, UsernamePasswordToken};
use symfony_security_core::authentication_events::AUTHENTICATION_SUCCESS;
use symfony_security_core::event::AuthenticationSuccessEvent;
use symfony_security_core::exception::Class;
use symfony_security_core::user::user_checker_interface::UserCheckerInterface;
use symfony_security_core::user::{InMemoryUser, UserRef};

use crate::common::{RecordingLogger, request};

const DUMMY_SUPPORTS_AUTHENTICATOR: &str =
    "Symfony\\Component\\Security\\Http\\Tests\\Fixtures\\DummySupportsAuthenticator";

/// `class DummySupportsAuthenticator`, counting `supports()` calls.
struct DummySupportsAuthenticator {
    supports: Option<bool>,
    calls: AtomicUsize,
}

impl AuthenticatorInterface for DummySupportsAuthenticator {
    fn class(&self) -> &str {
        DUMMY_SUPPORTS_AUTHENTICATOR
    }

    fn supports(&self, _request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.supports)
    }

    fn authenticate(&self, _request: &RequestHandle) -> Result<Passport, Throwable> {
        Err(no_return("authenticate", "Passport"))
    }

    fn create_token(
        &self,
        _passport: &mut Passport,
        _firewall_name: &str,
    ) -> Result<TokenRef, Throwable> {
        Err(no_return("createToken", "TokenInterface"))
    }

    fn on_authentication_success(
        &self,
        _request: &RequestHandle,
        _token: &TokenRef,
        _firewall_name: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        Ok(None)
    }

    fn on_authentication_failure(
        &self,
        _request: &RequestHandle,
        _exception: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        Ok(None)
    }
}

/// The `TypeError` PHP throws when a method with an empty body returns.
fn no_return(method: &str, class: &str) -> Throwable {
    PhpException::new(
        PhpClass::TypeError,
        format!("{DUMMY_SUPPORTS_AUTHENTICATOR}::{method}(): Return value must be of type {class}, none returned"),
    )
    .throwable()
}

fn create_dummy_supports_authenticator(supports: Option<bool>) -> Arc<DummySupportsAuthenticator> {
    Arc::new(DummySupportsAuthenticator {
        supports,
        calls: AtomicUsize::new(0),
    })
}

fn value(authenticator: &Arc<DummySupportsAuthenticator>) -> Value {
    let authenticator: Arc<dyn AuthenticatorInterface> = authenticator.clone();
    AuthenticatorObject::value(&authenticator)
}

fn create_manager(authenticators: Vec<Value>) -> AuthenticatorManager {
    Setup::new().create_manager(authenticators, &[], None, ExposeSecurityLevel::None)
}

#[rstest]
#[case::lazy_lazy(&[None, None], None)]
#[case::lazy_unsupported(&[None, Some(false)], None)]
#[case::lazy_supported(&[None, Some(true)], Some(true))]
#[case::supported_unsupported(&[Some(true), Some(false)], Some(true))]
#[case::unsupported_unsupported(&[Some(false), Some(false)], Some(false))]
#[case::none(&[], Some(false))]
fn testSupports(#[case] supports: &[Option<bool>], #[case] result: Option<bool>) {
    let authenticators = supports
        .iter()
        .map(|s| value(&create_dummy_supports_authenticator(*s)))
        .collect();
    let manager = create_manager(authenticators);

    assert_eq!(result, manager.supports(&request()).unwrap());
}

#[test]
fn testSupportsInvalidAuthenticator() {
    let manager = create_manager(vec![StdClass::object(PhpArray::new())]);

    let e = manager.supports(&request()).unwrap_err();
    assert!(instance_of(&*e, "InvalidArgumentException"));
    assert_eq!(
        "Authenticator \"stdClass\" must implement \"Symfony\\Component\\Security\\Http\\Authenticator\\AuthenticatorInterface\".",
        message_of(&*e).to_string_lossy()
    );
}

#[test]
fn testSupportCheckedUponRequestAuthentication() {
    // the attribute stores the supported authenticators, returning false now
    // means support changed between calling supports() and authenticateRequest()
    // (which is the case with lazy firewalls)
    let authenticator = create_dummy_supports_authenticator(Some(false));
    let request = request();
    request.with_mut(|r| {
        r.attributes_mut().set(
            "_security_authenticators",
            Value::Array(PhpArray::list([value(&authenticator)])),
        );
    });

    // authenticate() is never called: the dummy authenticator fails in it
    let manager = create_manager(vec![value(&authenticator)]);
    assert!(manager.authenticate_request(&request).unwrap().is_none());
    assert_eq!(1, authenticator.calls.load(Ordering::SeqCst));
}

/// `setUp()`.
struct Setup {
    token_storage: Arc<TokenStorage>,
    event_dispatcher: Arc<EventDispatcher>,
    request: RequestHandle,
    user: UserRef,
    token: TokenRef,
    response: ResponseHandle,
}

impl Setup {
    fn new() -> Self {
        let user: UserRef =
            Arc::new(InMemoryUser::new(Some("wouter"), None, Vec::new(), true).unwrap());
        let token: TokenRef =
            Arc::new(UsernamePasswordToken::new(user.clone(), "main", Vec::new()).unwrap());
        Self {
            token_storage: Arc::new(TokenStorage::new()),
            event_dispatcher: Arc::new(EventDispatcher::new()),
            request: request(),
            user,
            token,
            response: Handle::new(Response::default()),
        }
    }

    /// `createManager($authenticators, $firewallName, $requiredBadges,
    /// $logger, $exposeSecurityErrors)`.
    fn create_manager(
        &self,
        authenticators: Vec<Value>,
        required_badges: &[&str],
        logger: Option<Arc<dyn LoggerInterface>>,
        expose_security_errors: ExposeSecurityLevel,
    ) -> AuthenticatorManager {
        AuthenticatorManager::new(
            authenticators,
            self.token_storage.clone(),
            self.event_dispatcher.clone(),
            "main",
            logger,
            expose_security_errors,
            required_badges.iter().map(|&b| b.to_owned()).collect(),
        )
    }

    /// `$this->request->attributes->set('_security_authenticators', $authenticators)`.
    fn set_authenticators(&self, authenticators: &[Arc<dyn AuthenticatorInterface>]) {
        let values = authenticators.iter().map(AuthenticatorObject::value);
        self.request.with_mut(|r| {
            r.attributes_mut().set(
                "_security_authenticators",
                Value::Array(PhpArray::list(values)),
            );
        });
    }

    /// A user loader that gives `$this->user`.
    fn user_badge(&self) -> UserBadge {
        let user = self.user.clone();
        UserBadge::with_loader("wouter", move |_, _| Ok(Some(user.clone()))).unwrap()
    }

    /// `$this->tokenStorage->getToken()` is the token.
    fn assert_token(&self, token: &TokenRef) {
        let stored = self.token_storage.get_token().unwrap().expect("a token");
        assert!(Arc::ptr_eq(&stored, token));
    }
}

#[fixture]
fn setup() -> Setup {
    Setup::new()
}

type Authenticate = Box<dyn Fn() -> Result<Passport, Throwable> + Send + Sync>;
type CreateToken = Box<dyn Fn(&mut Passport) -> TokenRef + Send + Sync>;

/// `$this->createMock(TestInteractiveAuthenticator::class)`: answers as
/// set, and records the calls of the methods.
#[derive(Default)]
struct TestInteractiveAuthenticator {
    supports: Option<bool>,
    interactive: bool,
    authenticate: Option<Authenticate>,
    create_token: Option<CreateToken>,
    success_response: Option<ResponseHandle>,
    failure_response: Option<ResponseHandle>,
    authenticate_calls: AtomicUsize,
    /// `onAuthenticationSuccess()`'s token and firewall name.
    successes: Mutex<Vec<(TokenRef, String)>>,
    /// `onAuthenticationFailure()`'s exception.
    failures: Mutex<Vec<Error>>,
}

const TEST_INTERACTIVE_AUTHENTICATOR: &str =
    "Symfony\\Component\\Security\\Http\\Tests\\Authentication\\TestInteractiveAuthenticator";

impl AuthenticatorInterface for TestInteractiveAuthenticator {
    fn class(&self) -> &str {
        TEST_INTERACTIVE_AUTHENTICATOR
    }

    fn supports(&self, _request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        Ok(self.supports)
    }

    fn authenticate(&self, _request: &RequestHandle) -> Result<Passport, Throwable> {
        self.authenticate_calls.fetch_add(1, Ordering::SeqCst);
        (self
            .authenticate
            .as_ref()
            .expect("authenticate() is not stubbed"))()
    }

    fn create_token(
        &self,
        passport: &mut Passport,
        _firewall_name: &str,
    ) -> Result<TokenRef, Throwable> {
        Ok((self
            .create_token
            .as_ref()
            .expect("createToken() is not stubbed"))(
            passport
        ))
    }

    fn on_authentication_success(
        &self,
        _request: &RequestHandle,
        token: &TokenRef,
        firewall_name: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        self.successes
            .lock()
            .unwrap()
            .push((token.clone(), firewall_name.to_owned()));
        Ok(self.success_response.clone())
    }

    fn on_authentication_failure(
        &self,
        _request: &RequestHandle,
        exception: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        self.failures.lock().unwrap().push(exception.clone());
        Ok(self.failure_response.clone())
    }

    fn is_interactive(&self) -> bool {
        self.interactive
    }
}

#[expect(clippy::unnecessary_wraps, reason = "the mock's fields are optional")]
fn returning(passport: impl Fn() -> Passport + Send + Sync + 'static) -> Option<Authenticate> {
    Some(Box::new(move || Ok(passport())))
}

#[expect(clippy::unnecessary_wraps, reason = "the mock's fields are optional")]
fn throwing(exception: Error) -> Option<Authenticate> {
    Some(Box::new(move || Err(Arc::new(exception.clone()))))
}

#[expect(clippy::unnecessary_wraps, reason = "the mock's fields are optional")]
fn token_of(token: &TokenRef) -> Option<CreateToken> {
    let token = token.clone();
    Some(Box::new(move |_| token.clone()))
}

fn shared(authenticator: TestInteractiveAuthenticator) -> Arc<TestInteractiveAuthenticator> {
    Arc::new(authenticator)
}

fn dyn_authenticator(
    authenticator: &Arc<TestInteractiveAuthenticator>,
) -> Arc<dyn AuthenticatorInterface> {
    authenticator.clone()
}

#[rstest]
#[case::first(0)]
#[case::second(1)]
fn testAuthenticateRequest(setup: Setup, #[case] matching_authenticator_index: usize) {
    let user = setup.user.clone();
    let matching_authenticator = shared(TestInteractiveAuthenticator {
        supports: Some(true),
        authenticate: returning(move || {
            let user = user.clone();
            Passport::self_validating(
                UserBadge::with_loader("wouter", move |_, _| Ok(Some(user.clone()))).unwrap(),
                Vec::new(),
            )
        }),
        create_token: token_of(&setup.token),
        ..TestInteractiveAuthenticator::default()
    });
    let not_matching_authenticator = shared(TestInteractiveAuthenticator {
        supports: Some(false),
        ..TestInteractiveAuthenticator::default()
    });

    let authenticators = if matching_authenticator_index == 0 {
        vec![
            dyn_authenticator(&matching_authenticator),
            dyn_authenticator(&not_matching_authenticator),
        ]
    } else {
        vec![
            dyn_authenticator(&not_matching_authenticator),
            dyn_authenticator(&matching_authenticator),
        ]
    };
    setup.set_authenticators(&authenticators);

    let listener_called = Arc::new(AtomicBool::new(false));
    let called = listener_called.clone();
    let expected_authenticator = dyn_authenticator(&matching_authenticator);
    let expected_user = setup.user.clone();
    setup
        .event_dispatcher
        .add_listener(
            CheckPassportEvent::CLASS,
            Listener::closure(move |event, _, _| {
                let event = event.downcast_mut::<CheckPassportEvent>().unwrap();
                if Arc::ptr_eq(&event.get_authenticator(), &expected_authenticator)
                    && Arc::ptr_eq(&event.get_passport().get_user().unwrap(), &expected_user)
                {
                    called.store(true, Ordering::SeqCst);
                }
                Ok(())
            }),
            0,
        )
        .unwrap();

    let values = authenticators
        .iter()
        .map(AuthenticatorObject::value)
        .collect();
    let manager = setup.create_manager(values, &[], None, ExposeSecurityLevel::None);
    assert!(
        manager
            .authenticate_request(&setup.request)
            .unwrap()
            .is_none()
    );
    assert!(
        listener_called.load(Ordering::SeqCst),
        "The CheckPassportEvent listener is not called"
    );
    setup.assert_token(&setup.token);
    assert_eq!(
        0,
        not_matching_authenticator
            .authenticate_calls
            .load(Ordering::SeqCst)
    );
}

#[rstest]
fn testNoCredentialsValidated(setup: Setup) {
    let user = setup.user.clone();
    let authenticator = shared(TestInteractiveAuthenticator {
        authenticate: returning(move || {
            let user = user.clone();
            Passport::new(
                UserBadge::with_loader("wouter", move |_, _| Ok(Some(user.clone()))).unwrap(),
                PasswordCredentials::new("pass"),
                Vec::new(),
            )
        }),
        ..TestInteractiveAuthenticator::default()
    });
    setup.set_authenticators(&[dyn_authenticator(&authenticator)]);

    let manager = setup.create_manager(
        vec![AuthenticatorObject::value(&dyn_authenticator(
            &authenticator,
        ))],
        &[],
        None,
        ExposeSecurityLevel::None,
    );
    manager.authenticate_request(&setup.request).unwrap();

    let failures = authenticator.failures.lock().unwrap();
    assert_eq!(1, failures.len());
    assert!(failures[0].is_a("BadCredentialsException"));
}

#[rstest]
fn testRequiredBadgeMissing(setup: Setup) {
    let authenticator = shared(TestInteractiveAuthenticator {
        authenticate: returning(|| {
            Passport::self_validating(
                UserBadge::new("wouter", None, None, None).unwrap(),
                Vec::new(),
            )
        }),
        ..TestInteractiveAuthenticator::default()
    });
    setup.set_authenticators(&[dyn_authenticator(&authenticator)]);

    let manager = setup.create_manager(
        vec![AuthenticatorObject::value(&dyn_authenticator(
            &authenticator,
        ))],
        &[php2rs_rustfony_security_http::authenticator::passport::badge::csrf_token_badge::CLASS],
        None,
        ExposeSecurityLevel::None,
    );
    manager.authenticate_request(&setup.request).unwrap();

    let failures = authenticator.failures.lock().unwrap();
    assert_eq!(1, failures.len());
    assert_eq!(
        "Authentication failed; Some badges marked as required by the firewall config are not available on the passport: \"Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Badge\\CsrfTokenBadge\".",
        failures[0].message
    );
}

#[rstest]
fn testAllRequiredBadgesPresent(setup: Setup) {
    let csrf_badge = Arc::new(CsrfTokenBadge::new("csrfid", Some("csrftoken".to_owned())));
    csrf_badge.mark_resolved();
    let user = setup.user.clone();
    let authenticator = shared(TestInteractiveAuthenticator {
        authenticate: returning(move || {
            let badge: BadgeRef = csrf_badge.clone();
            Passport::self_validating(
                UserBadge::new("wouter", None, None, None).unwrap(),
                vec![badge],
            )
        }),
        create_token: Some(Box::new(move |_| {
            Arc::new(UsernamePasswordToken::new(user.clone(), "main", Vec::new()).unwrap())
        })),
        ..TestInteractiveAuthenticator::default()
    });
    setup.set_authenticators(&[dyn_authenticator(&authenticator)]);

    let manager = setup.create_manager(
        vec![AuthenticatorObject::value(&dyn_authenticator(
            &authenticator,
        ))],
        &[php2rs_rustfony_security_http::authenticator::passport::badge::csrf_token_badge::CLASS],
        None,
        ExposeSecurityLevel::None,
    );
    manager.authenticate_request(&setup.request).unwrap();

    assert_eq!(1, authenticator.successes.lock().unwrap().len());
}

/// A listener of `AuthenticationTokenCreatedEvent` that sets the token.
fn modify_token(setup: &Setup, modified_token: &TokenRef) -> Arc<AtomicBool> {
    let listener_called = Arc::new(AtomicBool::new(false));
    let called = listener_called.clone();
    let modified_token = modified_token.clone();
    setup
        .event_dispatcher
        .add_listener(
            AuthenticationTokenCreatedEvent::CLASS,
            Listener::closure(move |event, _, _| {
                let event = event
                    .downcast_mut::<AuthenticationTokenCreatedEvent>()
                    .unwrap();
                event.set_authenticated_token(modified_token.clone());
                called.store(true, Ordering::SeqCst);
                Ok(())
            }),
            0,
        )
        .unwrap();
    listener_called
}

#[rstest]
fn testAuthenticateRequestCanModifyTokenFromEvent(setup: Setup) {
    let badge_setup = setup.user_badge();
    let badge = Mutex::new(Some(badge_setup));
    let authenticator = shared(TestInteractiveAuthenticator {
        authenticate: returning(move || {
            Passport::self_validating(badge.lock().unwrap().take().unwrap(), Vec::new())
        }),
        create_token: token_of(&setup.token),
        ..TestInteractiveAuthenticator::default()
    });
    setup.set_authenticators(&[dyn_authenticator(&authenticator)]);

    let modified_token: TokenRef =
        Arc::new(UsernamePasswordToken::new(setup.user.clone(), "main", Vec::new()).unwrap());
    let listener_called = modify_token(&setup, &modified_token);

    let manager = setup.create_manager(
        vec![AuthenticatorObject::value(&dyn_authenticator(
            &authenticator,
        ))],
        &[],
        None,
        ExposeSecurityLevel::None,
    );
    assert!(
        manager
            .authenticate_request(&setup.request)
            .unwrap()
            .is_none()
    );
    assert!(
        listener_called.load(Ordering::SeqCst),
        "The AuthenticationTokenCreatedEvent listener is not called"
    );
    setup.assert_token(&modified_token);
}

#[rstest]
fn testAuthenticateUser(setup: Setup) {
    let badge: BadgeRef = Arc::new(UserBadge::new("alex", None, None, None).unwrap());
    let expected_badge = badge.clone();
    let token = setup.token.clone();
    let authenticator = shared(TestInteractiveAuthenticator {
        success_response: Some(setup.response.clone()),
        create_token: Some(Box::new(move |passport| {
            let mut attributes = PhpArray::new();
            attributes.insert("attr", Value::from("foo"));
            attributes.insert("attr2", Value::from("bar"));
            assert_eq!(&attributes, passport.get_attributes());
            let badges = passport.get_badges();
            assert_eq!(1, badges.len());
            assert_eq!(
                php2rs_rustfony_security_http::authenticator::passport::badge::user_badge::CLASS,
                badges[0].0
            );
            assert!(Arc::ptr_eq(&badges[0].1, &expected_badge));
            token.clone()
        })),
        ..TestInteractiveAuthenticator::default()
    });

    let manager = setup.create_manager(
        vec![AuthenticatorObject::value(&dyn_authenticator(
            &authenticator,
        ))],
        &[],
        None,
        ExposeSecurityLevel::None,
    );
    let mut attributes = PhpArray::new();
    attributes.insert("attr", Value::from("foo"));
    attributes.insert("attr2", Value::from("bar"));
    manager
        .authenticate_user(
            setup.user.clone(),
            &dyn_authenticator(&authenticator),
            &setup.request,
            vec![badge],
            attributes,
        )
        .unwrap();

    setup.assert_token(&setup.token);
}

#[rstest]
fn testAuthenticateUserCanModifyTokenFromEvent(setup: Setup) {
    let authenticator = shared(TestInteractiveAuthenticator {
        create_token: token_of(&setup.token),
        success_response: Some(setup.response.clone()),
        ..TestInteractiveAuthenticator::default()
    });

    let modified_token: TokenRef =
        Arc::new(UsernamePasswordToken::new(setup.user.clone(), "main", Vec::new()).unwrap());
    let listener_called = modify_token(&setup, &modified_token);

    let manager = setup.create_manager(
        vec![AuthenticatorObject::value(&dyn_authenticator(
            &authenticator,
        ))],
        &[],
        None,
        ExposeSecurityLevel::None,
    );
    manager
        .authenticate_user(
            setup.user.clone(),
            &dyn_authenticator(&authenticator),
            &setup.request,
            Vec::new(),
            PhpArray::new(),
        )
        .unwrap();
    assert!(
        listener_called.load(Ordering::SeqCst),
        "The AuthenticationTokenCreatedEvent listener is not called"
    );
    setup.assert_token(&modified_token);
}

/// `$this->createMock(UserCheckerInterface::class)`: `checkPostAuth()`
/// records the user and throws an `AccountExpiredException`.
#[derive(Default)]
struct ExpiredUserChecker {
    post_auth: Mutex<Vec<UserRef>>,
}

impl UserCheckerInterface for ExpiredUserChecker {
    fn check_pre_auth(&self, _user: &UserRef) -> Result<(), Error> {
        Ok(())
    }

    fn check_post_auth(&self, user: &UserRef, _token: Option<&TokenRef>) -> Result<(), Error> {
        self.post_auth.lock().unwrap().push(user.clone());
        Err(Error::new(Class::AccountExpired, ""))
    }
}

#[rstest]
fn testAuthenticateUserRunsThePostAuthCheckOfTheUserChecker(setup: Setup) {
    let authenticator = shared(TestInteractiveAuthenticator {
        create_token: token_of(&setup.token),
        ..TestInteractiveAuthenticator::default()
    });

    let user_checker = Arc::new(ExpiredUserChecker::default());
    setup
        .event_dispatcher
        .add_listener(
            AUTHENTICATION_SUCCESS,
            Listener::closure({
                let listener = UserCheckerListener::new(user_checker.clone(), None, false);
                move |event, _, _| {
                    let event = event.downcast_mut::<AuthenticationSuccessEvent>().unwrap();
                    Ok(listener.post_check_credentials(event)?)
                }
            }),
            0,
        )
        .unwrap();

    let manager = setup.create_manager(
        vec![AuthenticatorObject::value(&dyn_authenticator(
            &authenticator,
        ))],
        &[],
        None,
        ExposeSecurityLevel::None,
    );

    let Err(e) = manager.authenticate_user(
        setup.user.clone(),
        &dyn_authenticator(&authenticator),
        &setup.request,
        Vec::new(),
        PhpArray::new(),
    ) else {
        panic!("The user checker should have rejected the user.");
    };
    assert!(
        matches!(e.downcast_ref::<Error>(), Some(e) if matches!(e.class, Class::AccountExpired)),
        "{e}"
    );

    let checked = user_checker.post_auth.lock().unwrap();
    assert_eq!(1, checked.len());
    assert!(Arc::ptr_eq(&checked[0], &setup.user));
    assert_eq!(0, authenticator.successes.lock().unwrap().len());
    assert!(setup.token_storage.get_token().unwrap().is_none());
}

/// An interactive authenticator that gives `$this->user`'s passport and
/// `$this->token`, and `$this->response` on success.
fn interactive_authenticator(setup: &Setup) -> Arc<TestInteractiveAuthenticator> {
    let user = setup.user.clone();
    shared(TestInteractiveAuthenticator {
        interactive: true,
        authenticate: returning(move || {
            let user = user.clone();
            Passport::self_validating(
                UserBadge::with_loader("wouter", move |_, _| Ok(Some(user.clone()))).unwrap(),
                Vec::new(),
            )
        }),
        create_token: token_of(&setup.token),
        success_response: Some(setup.response.clone()),
        ..TestInteractiveAuthenticator::default()
    })
}

/// `onAuthenticationSuccess()` was called once, with `$this->token` and
/// `'main'`.
fn assert_succeeded_once(setup: &Setup, authenticator: &TestInteractiveAuthenticator) {
    let successes = authenticator.successes.lock().unwrap();
    assert_eq!(1, successes.len());
    assert!(Arc::ptr_eq(&successes[0].0, &setup.token));
    assert_eq!("main", successes[0].1);
}

#[rstest]
fn testInteractiveAuthenticator(setup: Setup) {
    let authenticator = interactive_authenticator(&setup);
    setup.set_authenticators(&[dyn_authenticator(&authenticator)]);

    let manager = setup.create_manager(
        vec![AuthenticatorObject::value(&dyn_authenticator(
            &authenticator,
        ))],
        &[],
        None,
        ExposeSecurityLevel::None,
    );
    let response = manager
        .authenticate_request(&setup.request)
        .unwrap()
        .unwrap();
    assert!(response.same(&setup.response));
    setup.assert_token(&setup.token);
    assert_succeeded_once(&setup, &authenticator);
}

#[rstest]
fn testLegacyInteractiveAuthenticator(setup: Setup) {
    // InteractiveAuthenticatorInterface is AuthenticatorInterface's
    // is_interactive() here
    let authenticator = interactive_authenticator(&setup);
    setup.set_authenticators(&[dyn_authenticator(&authenticator)]);

    let manager = setup.create_manager(
        vec![AuthenticatorObject::value(&dyn_authenticator(
            &authenticator,
        ))],
        &[],
        None,
        ExposeSecurityLevel::None,
    );
    let response = manager
        .authenticate_request(&setup.request)
        .unwrap()
        .unwrap();
    assert!(response.same(&setup.response));
    setup.assert_token(&setup.token);
    assert_succeeded_once(&setup, &authenticator);
}

/// An authenticator whose `authenticate()` throws `exception` and whose
/// `onAuthenticationFailure()` gives `$this->response`.
fn failing_authenticator(setup: &Setup, exception: Error) -> Arc<TestInteractiveAuthenticator> {
    shared(TestInteractiveAuthenticator {
        authenticate: throwing(exception),
        failure_response: Some(setup.response.clone()),
        ..TestInteractiveAuthenticator::default()
    })
}

/// The one `onAuthenticationFailure()` exception.
fn the_failure(authenticator: &TestInteractiveAuthenticator) -> Error {
    let failures = authenticator.failures.lock().unwrap();
    assert_eq!(1, failures.len());
    failures[0].clone()
}

/// `onAuthenticationFailure()` gets `invalid_user_exception`, or a
/// `BadCredentialsException` with it as previous when it is `hidden`.
fn exposes_or_hides(
    setup: &Setup,
    invalid_user_exception: &Error,
    expose_security_errors: ExposeSecurityLevel,
    hidden: bool,
) {
    let authenticator = failing_authenticator(setup, invalid_user_exception.clone());
    setup.set_authenticators(&[dyn_authenticator(&authenticator)]);

    let manager = setup.create_manager(
        vec![AuthenticatorObject::value(&dyn_authenticator(
            &authenticator,
        ))],
        &[],
        None,
        expose_security_errors,
    );
    let response = manager
        .authenticate_request(&setup.request)
        .unwrap()
        .unwrap();
    assert!(response.same(&setup.response));

    let e = the_failure(&authenticator);
    if hidden {
        assert!(e.is_a("BadCredentialsException"));
        let previous = e.previous.as_deref().expect("a previous exception");
        assert_eq!(invalid_user_exception.class.name(), previous.class.name());
        assert_eq!(invalid_user_exception.message, previous.message);
    } else {
        assert_eq!(invalid_user_exception.class.name(), e.class.name());
        assert!(e.previous.is_none());
    }
}

#[rstest]
fn testAuthenticateRequestHidesInvalidUserExceptions(setup: Setup) {
    exposes_or_hides(
        &setup,
        &Error::new(Class::UserNotFound(None), "Username could not be found."),
        ExposeSecurityLevel::None,
        true,
    );
}

#[rstest]
fn testAuthenticateRequestShowsAccountStatusException(setup: Setup) {
    exposes_or_hides(
        &setup,
        &Error::new(Class::Locked, ""),
        ExposeSecurityLevel::AccountStatus,
        false,
    );
}

#[rstest]
fn testAuthenticateRequestHidesInvalidAccountStatusException(setup: Setup) {
    exposes_or_hides(
        &setup,
        &Error::new(Class::Locked, ""),
        ExposeSecurityLevel::None,
        true,
    );
}

/// `new class extends AbstractLogger`, keeping the contexts with an
/// `authenticator` entry.
#[derive(Default)]
struct ContextLogger {
    log_contexts: Mutex<Vec<Context>>,
}

impl LoggerInterface for ContextLogger {
    fn log(&self, _level: LogLevel, _message: &str, context: Context) {
        if context.iter().any(|(key, _)| key == "authenticator") {
            self.log_contexts.lock().unwrap().push(context);
        }
    }
}

#[rstest]
fn testLogsUseTheDecoratedAuthenticatorWhenItIsTraceable(setup: Setup) {
    let authenticator = interactive_authenticator(&setup);
    let traceable: Arc<dyn AuthenticatorInterface> = Arc::new(TraceableAuthenticator::new(
        dyn_authenticator(&authenticator),
    ));
    setup.set_authenticators(&[traceable]);

    let logger = Arc::new(ContextLogger::default());
    let manager = setup.create_manager(
        vec![AuthenticatorObject::value(&dyn_authenticator(
            &authenticator,
        ))],
        &[],
        Some(logger.clone()),
        ExposeSecurityLevel::None,
    );
    let response = manager
        .authenticate_request(&setup.request)
        .unwrap()
        .unwrap();
    assert!(response.same(&setup.response));
    let contexts = logger.log_contexts.lock().unwrap();
    let authenticator_entry = contexts[0]
        .iter()
        .find(|(key, _)| key == "authenticator")
        .map(|(_, value)| value);
    let Some(ContextValue::String(class)) = authenticator_entry else {
        panic!("no authenticator class in {:?}", contexts[0]);
    };
    assert!(class.contains(TEST_INTERACTIVE_AUTHENTICATOR));
    setup.assert_token(&setup.token);
    assert_succeeded_once(&setup, &authenticator);
}

const ERASE_CREDENTIALS_DEPRECATION: &str = "Since symfony/security-http 8.1: Passing the \"$eraseCredentials\" argument to \"Symfony\\Component\\Security\\Http\\Authentication\\AuthenticatorManager::__construct()\" is deprecated, as the \"eraseCredentials()\" method was removed in Symfony 8.0.";

fn deprecation_messages(
    deprecations: &[symfony_deprecation_contracts::Deprecation],
) -> Vec<String> {
    deprecations
        .iter()
        .map(|d| String::from_utf8_lossy(&d.message).into_owned())
        .collect()
}

#[rstest]
fn testEraseCredentialsConstructorArgDeprecation(setup: Setup) {
    let (_, deprecations) = collect(|| {
        AuthenticatorManager::with_erase_credentials(
            Vec::new(),
            setup.token_storage.clone(),
            setup.event_dispatcher.clone(),
            "main",
            None,
            false,
            None,
            Vec::new(),
        )
    });

    assert_eq!(
        vec![ERASE_CREDENTIALS_DEPRECATION.to_owned()],
        deprecation_messages(&deprecations)
    );
}

#[rstest]
fn testEraseCredentialsConstructorArgDeprecationWithFullLegacyPositionalArgs(setup: Setup) {
    let (manager, deprecations) = collect(|| {
        AuthenticatorManager::with_erase_credentials(
            Vec::new(),
            setup.token_storage.clone(),
            setup.event_dispatcher.clone(),
            "main",
            None,
            false,
            Some(ExposeSecurityLevel::All),
            vec!["BadgeX".to_owned()],
        )
    });

    assert_eq!(
        vec![ERASE_CREDENTIALS_DEPRECATION.to_owned()],
        deprecation_messages(&deprecations)
    );
    assert_eq!(ExposeSecurityLevel::All, manager.expose_security_errors());
    assert_eq!(["BadgeX".to_owned()], manager.required_badges());
}

#[test]
fn testSupportsLogsOneRecordListingTheCheckedAuthenticators() {
    let supporting = Arc::new(TestInteractiveAuthenticator {
        supports: Some(true),
        ..TestInteractiveAuthenticator::default()
    });
    let skipped = create_dummy_supports_authenticator(Some(false));

    let logger = Arc::new(RecordingLogger::default());
    let setup = Setup::new();
    let manager = setup.create_manager(
        vec![
            value(&skipped),
            AuthenticatorObject::value(&dyn_authenticator(&supporting)),
        ],
        &[],
        Some(logger.clone()),
        ExposeSecurityLevel::None,
    );

    assert_eq!(Some(true), manager.supports(&setup.request).unwrap());
    let classes =
        |class: &str| ContextValue::Value(Value::Array(PhpArray::list([Value::from(class)])));
    assert_eq!(
        vec![(
            LogLevel::Debug,
            "Checked for authenticator support.".to_owned(),
            vec![
                ("firewall_name".to_owned(), ContextValue::from("main")),
                (
                    "supporting_authenticators".to_owned(),
                    classes(TEST_INTERACTIVE_AUTHENTICATOR)
                ),
                (
                    "skipped_authenticators".to_owned(),
                    classes(DUMMY_SUPPORTS_AUTHENTICATOR)
                ),
            ]
        )],
        *logger.records.lock().unwrap()
    );
}
