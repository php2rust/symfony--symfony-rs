//! Port of Symfony\Component\Security\Http\Tests\Firewall\SwitchUserListenerTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Tests/Firewall/SwitchUserListenerTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_security_http::event::SwitchUserEvent;
use php2rs_rustfony_security_http::firewall::{FirewallListenerInterface, SwitchUserListener};
use php2rs_rustfony_security_http::http_utils::UrlGenerator;
use php2rs_rustfony_security_http::security_events::SWITCH_USER;
use rstest::{fixture, rstest};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface, Listener};
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::{Throwable, instance_of, message_of};
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_routing::exception::Error as RoutingError;
use symfony_routing::url_generator::ReferenceType;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::authentication::token::{
    SwitchUserToken, TokenInterface, TokenRef, UsernamePasswordToken,
};
use symfony_security_core::authorization::AccessDecision;
use symfony_security_core::authorization::access_decision_manager::AccessDecisionManagerInterface;
use symfony_security_core::user::in_memory_user_checker::InMemoryUserChecker;
use symfony_security_core::user::in_memory_user_provider::InMemoryUserProvider;
use symfony_security_core::user::user_checker_interface::UserCheckerInterface;
use symfony_security_core::user::user_interface::{EquatableInterface, user_of};
use symfony_security_core::user::user_provider_interface::UserProviderInterface;
use symfony_security_core::user::{InMemoryUser, UserRef};

use crate::common::{
    MockCsrfTokenManager, create_request, http_utils, kernel, post_request, request,
};

const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;

struct Case {
    token_storage: Arc<TokenStorage>,
    user_provider: Arc<InMemoryUserProvider>,
    access_decision_manager: Arc<MockAccessDecisionManager>,
    request: RequestHandle,
    event: RequestEvent,
}

/// `setUp()`.
#[fixture]
fn case() -> Case {
    Case::handling(request())
}

impl Case {
    /// `setUp()`, for this request.
    fn handling(request: RequestHandle) -> Self {
        let mut users = PhpArray::new();
        users.insert("kuba", Value::Array(PhpArray::new()));

        Self {
            token_storage: Arc::new(TokenStorage::new()),
            user_provider: Arc::new(InMemoryUserProvider::new(&users).unwrap()),
            access_decision_manager: Arc::new(MockAccessDecisionManager::returning(false)),
            event: RequestEvent::new(kernel(), request.clone(), Some(MAIN_REQUEST)),
            request,
        }
    }

    /// `new SwitchUserListener($this->tokenStorage, $userProvider,
    /// $userChecker, 'provider123', $accessDecisionManager)`.
    fn listener(
        &self,
        user_provider: Option<Arc<dyn UserProviderInterface>>,
        user_checker: Option<Arc<dyn UserCheckerInterface>>,
        access_decision_manager: Option<Arc<MockAccessDecisionManager>>,
    ) -> SwitchUserListener {
        SwitchUserListener::new(
            self.token_storage.clone(),
            user_provider.unwrap_or_else(|| self.user_provider.clone()),
            user_checker.unwrap_or_else(|| Arc::new(InMemoryUserChecker)),
            "provider123",
            access_decision_manager.unwrap_or_else(|| self.access_decision_manager.clone()),
        )
        .unwrap()
    }

    /// `$this->request->query->set('_switch_user', $value)`.
    fn set_switch_user(&self, value: &str) {
        self.request.with_mut(|r| {
            r.query_mut()
                .set("_switch_user", Value::from(value))
                .unwrap();
        });
    }

    /// `assertTrue($listener->supports($request))`, then
    /// `$listener->authenticate($this->event)`.
    fn authenticate(&mut self, listener: &SwitchUserListener) -> Result<(), Throwable> {
        assert_eq!(listener.supports(&self.request).unwrap(), Some(true));
        listener.authenticate(&mut self.event)
    }

    /// `$this->request->query->all()` is empty and `QUERY_STRING` is `$expected`.
    fn query_string(&self) -> (usize, Value) {
        self.request.with_mut(|r| {
            (
                r.query().all().len(),
                r.server().get("QUERY_STRING", Value::Null),
            )
        })
    }

    /// `$this->event->getResponse()->getTargetUrl()` (a redirect: its
    /// `Location` header) and `$this->request->getUri()`.
    fn target_url(&self) -> (PhpString, PhpString) {
        let response = self.event.get_response().expect("a response");
        let target = response.with(|response| {
            assert_eq!(302, response.get_status_code());
            response
                .headers()
                .get("Location", None)
                .expect("a RedirectResponse")
        });
        (target, self.request.with_mut(|r| r.get_uri().unwrap()))
    }
}

/// `new InMemoryUser($username, $password, $roles)`.
fn user(username: &str, password: Option<&str>, roles: &[&str]) -> UserRef {
    InMemoryUser::new(
        Some(username),
        password,
        roles.iter().map(|&role| role.to_owned()).collect(),
        true,
    )
    .unwrap()
    .into_ref()
}

/// `new UsernamePasswordToken($user, $firewallName, $roles)`.
fn username_password_token(user: UserRef, firewall_name: &str, roles: &[&str]) -> TokenRef {
    UsernamePasswordToken::new(
        user,
        firewall_name,
        roles.iter().map(|&role| role.to_owned()).collect(),
    )
    .unwrap()
    .into_ref()
}

/// `new SwitchUserToken(new InMemoryUser('username', '', ['ROLE_USER']),
/// 'key', ['ROLE_USER'], $originalToken)`.
fn switch_user_token(original_token: &TokenRef) -> TokenRef {
    SwitchUserToken::new(
        user("username", Some(""), &["ROLE_USER"]),
        "key",
        vec!["ROLE_USER".to_owned()],
        original_token.clone(),
        None,
    )
    .unwrap()
    .into_ref()
}

/// `$this->createMock(AccessDecisionManagerInterface::class)`: `decide()`
/// returns `$granted` and records its calls.
struct MockAccessDecisionManager {
    granted: bool,
    calls: Mutex<Vec<(TokenRef, Vec<Value>, Value)>>,
    token_storage: Option<Arc<TokenStorage>>,
    stored_tokens: Mutex<Vec<Option<TokenRef>>>,
}

impl MockAccessDecisionManager {
    fn returning(granted: bool) -> Self {
        Self {
            granted,
            calls: Mutex::new(Vec::new()),
            token_storage: None,
            stored_tokens: Mutex::new(Vec::new()),
        }
    }

    /// Also records the token storage's token at each call.
    fn watching(granted: bool, token_storage: Arc<TokenStorage>) -> Self {
        Self {
            token_storage: Some(token_storage),
            ..Self::returning(granted)
        }
    }

    /// The one call: its token, attributes and the subject's identifier.
    fn once(&self) -> (TokenRef, Vec<Value>, String) {
        let calls = self.calls.lock().unwrap();
        assert_eq!(calls.len(), 1, "decide() must be called once");
        let (token, attributes, subject) = calls[0].clone();
        let identifier = user_of(&subject).map(|user| user.get_user_identifier());
        (token, attributes, identifier.unwrap_or_default())
    }
}

impl AccessDecisionManagerInterface for MockAccessDecisionManager {
    fn decide(
        &self,
        token: &TokenRef,
        attributes: &[Value],
        object: &Value,
        _access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        if let Some(storage) = &self.token_storage {
            self.stored_tokens
                .lock()
                .unwrap()
                .push(storage.get_token().unwrap());
        }
        self.calls
            .lock()
            .unwrap()
            .push((token.clone(), attributes.to_vec(), object.clone()));
        Ok(self.granted)
    }
}

/// `$this->createMock(UserCheckerInterface::class)`: records the users of
/// `checkPostAuth()`.
#[derive(Default)]
struct MockUserChecker {
    post_auth_users: Mutex<Vec<UserRef>>,
}

impl MockUserChecker {
    /// The identifier of the one `checkPostAuth()` user.
    fn once(&self) -> UserRef {
        let users = self.post_auth_users.lock().unwrap();
        assert_eq!(users.len(), 1, "checkPostAuth() must be called once");
        users[0].clone()
    }
}

impl UserCheckerInterface for MockUserChecker {
    fn check_pre_auth(&self, _user: &UserRef) -> Result<(), Error> {
        Ok(())
    }

    fn check_post_auth(&self, user: &UserRef, _token: Option<&TokenRef>) -> Result<(), Error> {
        self.post_auth_users.lock().unwrap().push(user.clone());
        Ok(())
    }
}

/// `$this->createMock(InMemoryUserProvider::class)`: `refreshUser()`
/// returns `$refreshed` and records its users.
struct MockUserProvider {
    refreshed: UserRef,
    refreshed_users: Mutex<Vec<UserRef>>,
}

impl MockUserProvider {
    fn returning(refreshed: &UserRef) -> Self {
        Self {
            refreshed: refreshed.clone(),
            refreshed_users: Mutex::new(Vec::new()),
        }
    }

    /// The one `refreshUser()` user.
    fn once(&self) -> UserRef {
        let users = self.refreshed_users.lock().unwrap();
        assert_eq!(users.len(), 1, "refreshUser() must be called once");
        users[0].clone()
    }
}

impl UserProviderInterface for MockUserProvider {
    fn refresh_user(&self, user: &UserRef) -> Result<UserRef, Error> {
        self.refreshed_users.lock().unwrap().push(user.clone());
        Ok(self.refreshed.clone())
    }

    fn supports_class(&self, _class: &str) -> bool {
        false
    }

    fn load_user_by_identifier(&self, _identifier: &str) -> Result<UserRef, Error> {
        unreachable!("loadUserByIdentifier() is not expected")
    }
}

/// `$this->createMock(EventDispatcherInterface::class)` expecting one
/// `dispatch()` of a `SwitchUserEvent` as `security.switch_user`: a real
/// dispatcher with a listener that records the event and may change it.
fn dispatcher(
    on_event: impl Fn(&mut SwitchUserEvent) + Send + Sync + 'static,
) -> (Arc<EventDispatcher>, Arc<AtomicUsize>) {
    let dispatcher = Arc::new(EventDispatcher::new());
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = calls.clone();
    dispatcher
        .add_listener(
            SWITCH_USER,
            Listener::closure(move |event, _, _| {
                counted.fetch_add(1, Ordering::SeqCst);
                on_event(event.downcast_mut::<SwitchUserEvent>().unwrap());
                Ok(())
            }),
            0,
        )
        .unwrap();
    (dispatcher, calls)
}

/// `expectException($class)`.
fn assert_exception(result: Result<(), Throwable>, class: &str) {
    let Err(e) = result else {
        panic!("{class} expected");
    };
    let error = e.downcast_ref::<Error>().expect("a security-core error");
    assert!(error.is_a(class), "{}", error.message);
}

#[rstest]
fn testFirewallNameIsRequired(case: Case) {
    let result = SwitchUserListener::new(
        case.token_storage.clone(),
        case.user_provider.clone(),
        Arc::new(InMemoryUserChecker),
        "",
        case.access_decision_manager,
    );

    let Err(e) = result else {
        panic!("InvalidArgumentException expected");
    };
    assert_eq!(
        (
            instance_of(&*e, "InvalidArgumentException"),
            message_of(&*e)
        ),
        (true, PhpString::from("$firewallName must not be empty."))
    );
}

#[rstest]
fn testEventIsIgnoredIfUsernameIsNotPassedWithTheRequest(case: Case) {
    let listener = case.listener(None, None, None);

    assert_eq!(
        listener.supports(case.event.get_request()).unwrap(),
        Some(false)
    );
}

#[rstest]
fn testExitUserThrowsAuthenticationExceptionIfNoCurrentToken(mut case: Case) {
    case.token_storage.set_token(None).unwrap();
    case.set_switch_user("_exit");
    let listener = case.listener(None, None, None);

    assert_exception(
        case.authenticate(&listener),
        "Symfony\\Component\\Security\\Core\\Exception\\AuthenticationCredentialsNotFoundException",
    );
}

#[rstest]
fn testExitUserThrowsAuthenticationExceptionIfOriginalTokenCannotBeFound(mut case: Case) {
    let token = username_password_token(
        user("username", Some(""), &["ROLE_FOO"]),
        "key",
        &["ROLE_FOO"],
    );
    case.token_storage.set_token(Some(token)).unwrap();
    case.set_switch_user(SwitchUserListener::EXIT_VALUE);
    let listener = case.listener(None, None, None);

    assert_exception(
        case.authenticate(&listener),
        "Symfony\\Component\\Security\\Core\\Exception\\AuthenticationCredentialsNotFoundException",
    );
}

#[rstest]
fn testExitUserUpdatesToken(mut case: Case) {
    let original_token = username_password_token(user("username", Some(""), &[]), "key", &[]);
    case.token_storage
        .set_token(Some(switch_user_token(&original_token)))
        .unwrap();
    case.set_switch_user(SwitchUserListener::EXIT_VALUE);
    let listener = case.listener(None, None, None);

    case.authenticate(&listener).unwrap();

    assert_eq!(case.query_string(), (0, Value::from("")));
    let (target, uri) = case.target_url();
    assert_eq!(target, uri);
    assert!(Arc::ptr_eq(
        &case.token_storage.get_token().unwrap().unwrap(),
        &original_token
    ));
}

/// `$this->createStub(UrlGeneratorInterface::class)`, whose `generate()`
/// gives this URL.
struct StubGenerator(&'static str);

impl UrlGenerator for StubGenerator {
    fn generate(
        &self,
        _name: &[u8],
        _parameters: PhpArray,
        _reference_type: ReferenceType,
    ) -> Result<PhpString, RoutingError> {
        Ok(PhpString::from(self.0))
    }

    fn context_base_url(&self) -> PhpString {
        PhpString::from("")
    }

    fn set_context_base_url(&self, _base_url: &[u8]) {}
}

#[rstest]
fn testExitUserDoesNotRedirectToTargetRoute(mut case: Case) {
    let original_token = username_password_token(user("username", Some(""), &[]), "key", &[]);
    case.token_storage
        .set_token(Some(switch_user_token(&original_token)))
        .unwrap();
    case.set_switch_user(SwitchUserListener::EXIT_VALUE);
    let listener = case
        .listener(None, None, None)
        .with_target_route(Some(Arc::new(StubGenerator(""))), Some("whatever"));

    case.authenticate(&listener).unwrap();

    let (target, uri) = case.target_url();
    assert_eq!(target, uri);
}

#[rstest]
fn testExitUserDispatchesEventWithRefreshedUser(mut case: Case) {
    let original_user = user("username", None, &[]);
    let refreshed_user = user("username", None, &[]);
    let user_provider = Arc::new(MockUserProvider::returning(&refreshed_user));
    let original_token = username_password_token(original_user.clone(), "key", &[]);
    case.token_storage
        .set_token(Some(switch_user_token(&original_token)))
        .unwrap();
    case.set_switch_user(SwitchUserListener::EXIT_VALUE);
    let target_users = Arc::new(Mutex::new(Vec::new()));
    let seen = target_users.clone();
    let (dispatcher, calls) = dispatcher(move |event| {
        seen.lock().unwrap().push(event.get_target_user().clone());
    });
    let listener = case
        .listener(Some(user_provider.clone()), None, None)
        .with_dispatcher(Some(dispatcher));

    case.authenticate(&listener).unwrap();

    assert!(Arc::ptr_eq(&user_provider.once(), &original_user));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(Arc::ptr_eq(
        &target_users.lock().unwrap()[0],
        &refreshed_user
    ));
}

#[rstest]
fn testSwitchUserIsDisallowed(mut case: Case) {
    let token = username_password_token(
        user("username", Some(""), &["ROLE_FOO"]),
        "key",
        &["ROLE_FOO"],
    );
    case.token_storage.set_token(Some(token.clone())).unwrap();
    case.set_switch_user("kuba");
    let access_decision_manager = Arc::new(MockAccessDecisionManager::returning(false));
    let listener = case.listener(None, None, Some(access_decision_manager.clone()));

    assert_exception(
        case.authenticate(&listener),
        "Symfony\\Component\\Security\\Core\\Exception\\AccessDeniedException",
    );
    let (decided_token, attributes, _) = access_decision_manager.once();
    assert!(Arc::ptr_eq(&decided_token, &token));
    assert_eq!(attributes, vec![Value::from("ROLE_ALLOWED_TO_SWITCH")]);
}

#[rstest]
fn testSwitchUserTurnsAuthenticationExceptionTo403(mut case: Case) {
    let token = username_password_token(
        user("username", Some(""), &["ROLE_ALLOWED_TO_SWITCH"]),
        "key",
        &["ROLE_ALLOWED_TO_SWITCH"],
    );
    case.token_storage.set_token(Some(token)).unwrap();
    case.set_switch_user("not-existing");
    let access_decision_manager = Arc::new(MockAccessDecisionManager::returning(false));
    let listener = case.listener(None, None, Some(access_decision_manager.clone()));

    assert_exception(
        case.authenticate(&listener),
        "Symfony\\Component\\Security\\Core\\Exception\\AccessDeniedException",
    );
    assert_eq!(access_decision_manager.calls.lock().unwrap().len(), 0);
}

#[rstest]
fn testSwitchUser(mut case: Case) {
    let token = username_password_token(
        user("username", Some(""), &["ROLE_FOO"]),
        "key",
        &["ROLE_FOO"],
    );
    case.token_storage.set_token(Some(token.clone())).unwrap();
    case.set_switch_user("kuba");
    let access_decision_manager = Arc::new(MockAccessDecisionManager::returning(true));
    let user_checker = Arc::new(MockUserChecker::default());
    let listener = case.listener(
        None,
        Some(user_checker.clone()),
        Some(access_decision_manager.clone()),
    );

    case.authenticate(&listener).unwrap();

    let (decided_token, attributes, subject) = access_decision_manager.once();
    assert!(Arc::ptr_eq(&decided_token, &token));
    assert_eq!(
        (attributes, subject),
        (
            vec![Value::from("ROLE_ALLOWED_TO_SWITCH")],
            "kuba".to_owned()
        )
    );
    assert_eq!(user_checker.once().get_user_identifier(), "kuba");
    assert_eq!(case.query_string(), (0, Value::from("")));
    assert!(is_username_password_token(&case.token_storage));
}

/// `assertInstanceOf(UsernamePasswordToken::class, $tokenStorage->getToken())`.
fn is_username_password_token(token_storage: &TokenStorage) -> bool {
    token_storage.get_token().unwrap().is_some_and(|token| {
        let object = &*token as &dyn php2rs_compatibility_tools::value::PhpObject;
        object.downcast_ref::<UsernamePasswordToken>().is_some()
            || object.downcast_ref::<SwitchUserToken>().is_some()
    })
}

#[rstest]
fn testSwitchUserAlreadySwitched(mut case: Case) {
    let original_token =
        username_password_token(user("original", None, &["ROLE_FOO"]), "key", &["ROLE_FOO"]);
    let already_switched_token = SwitchUserToken::new(
        user("switched_1", None, &["ROLE_BAR"]),
        "key",
        vec!["ROLE_BAR".to_owned()],
        original_token.clone(),
        None,
    )
    .unwrap()
    .into_ref();
    let token_storage = Arc::new(TokenStorage::new());
    token_storage
        .set_token(Some(already_switched_token))
        .unwrap();
    case.set_switch_user("kuba");
    let access_decision_manager = Arc::new(MockAccessDecisionManager::watching(
        true,
        token_storage.clone(),
    ));
    let user_checker = Arc::new(MockUserChecker::default());
    let listener = SwitchUserListener::new(
        token_storage.clone(),
        case.user_provider.clone(),
        user_checker.clone(),
        "provider123",
        access_decision_manager.clone(),
    )
    .unwrap()
    .with_stateless(false);

    case.authenticate(&listener).unwrap();

    // the token storage should also contain the original token for voters
    // depending on it
    let (decided_token, attributes, subject) = access_decision_manager.once();
    assert!(Arc::ptr_eq(&decided_token, &original_token));
    assert!(Arc::ptr_eq(
        access_decision_manager.stored_tokens.lock().unwrap()[0]
            .as_ref()
            .unwrap(),
        &original_token
    ));
    assert_eq!(
        (attributes, subject),
        (
            vec![Value::from("ROLE_ALLOWED_TO_SWITCH")],
            "kuba".to_owned()
        )
    );
    assert_eq!(user_checker.once().get_user_identifier(), "kuba");
    assert_eq!(case.query_string(), (0, Value::from("")));
    let token = token_storage.get_token().unwrap().unwrap();
    let switched = (&*token as &dyn php2rs_compatibility_tools::value::PhpObject)
        .downcast_ref::<SwitchUserToken>()
        .expect("a SwitchUserToken");
    assert_eq!(switched.get_user_identifier(), "kuba");
    assert!(Arc::ptr_eq(switched.get_original_token(), &original_token));
}

#[rstest]
fn testSwitchUserWorksWithFalsyUsernames(mut case: Case) {
    let token =
        username_password_token(user("kuba", Some(""), &["ROLE_FOO"]), "key", &["ROLE_FOO"]);
    case.token_storage.set_token(Some(token.clone())).unwrap();
    case.set_switch_user("0");
    let falsy_user = user("0", None, &[]);
    case.user_provider.create_user(&falsy_user).unwrap();
    let access_decision_manager = Arc::new(MockAccessDecisionManager::returning(true));
    let user_checker = Arc::new(MockUserChecker::default());
    let listener = case.listener(
        None,
        Some(user_checker.clone()),
        Some(access_decision_manager.clone()),
    );

    case.authenticate(&listener).unwrap();

    let (decided_token, attributes, _) = access_decision_manager.once();
    assert!(Arc::ptr_eq(&decided_token, &token));
    assert_eq!(attributes, vec![Value::from("ROLE_ALLOWED_TO_SWITCH")]);
    let falsy = (&*falsy_user as &dyn php2rs_compatibility_tools::value::PhpObject)
        .downcast_ref::<InMemoryUser>()
        .unwrap();
    assert!(falsy.is_equal_to(&*user_checker.once()));
    assert_eq!(case.query_string(), (0, Value::from("")));
    assert!(is_username_password_token(&case.token_storage));
}

#[rstest]
fn testSwitchUserKeepsOtherQueryStringParameters(mut case: Case) {
    let token = username_password_token(
        user("username", Some(""), &["ROLE_FOO"]),
        "key",
        &["ROLE_FOO"],
    );
    case.token_storage.set_token(Some(token.clone())).unwrap();
    case.request.with_mut(|r| {
        let mut query = PhpArray::new();
        query.insert("_switch_user", Value::from("kuba"));
        query.insert("page", Value::Int(3));
        query.insert("section", Value::Int(2));
        r.query_mut().replace(query).unwrap();
    });
    let access_decision_manager = Arc::new(MockAccessDecisionManager::returning(true));
    let user_checker = Arc::new(MockUserChecker::default());
    let listener = case.listener(
        None,
        Some(user_checker.clone()),
        Some(access_decision_manager.clone()),
    );

    case.authenticate(&listener).unwrap();

    let (decided_token, attributes, subject) = access_decision_manager.once();
    assert!(Arc::ptr_eq(&decided_token, &token));
    assert_eq!(
        (attributes, subject),
        (
            vec![Value::from("ROLE_ALLOWED_TO_SWITCH")],
            "kuba".to_owned()
        )
    );
    assert_eq!(user_checker.once().get_user_identifier(), "kuba");
    assert_eq!(case.query_string().1, Value::from("page=3&section=2"));
    assert!(is_username_password_token(&case.token_storage));
}

#[rstest]
fn testSwitchUserWithReplacedToken(mut case: Case) {
    let token = username_password_token(
        user("username", Some("password"), &[]),
        "provider123",
        &["ROLE_FOO"],
    );
    let replaced_token = username_password_token(
        user("replaced", Some("password"), &[]),
        "provider123",
        &["ROLE_BAR"],
    );
    case.token_storage.set_token(Some(token.clone())).unwrap();
    case.set_switch_user("kuba");
    let access_decision_manager = Arc::new(MockAccessDecisionManager::returning(true));
    let replacement = replaced_token.clone();
    let (dispatcher, calls) = dispatcher(move |event| {
        if event.get_target_user().get_user_identifier() == "kuba" {
            event.set_token(replacement.clone());
        }
    });
    let listener = case
        .listener(None, None, Some(access_decision_manager.clone()))
        .with_dispatcher(Some(dispatcher));

    case.authenticate(&listener).unwrap();

    let (decided_token, attributes, subject) = access_decision_manager.once();
    assert!(Arc::ptr_eq(&decided_token, &token));
    assert_eq!(
        (attributes, subject),
        (
            vec![Value::from("ROLE_ALLOWED_TO_SWITCH")],
            "kuba".to_owned()
        )
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(Arc::ptr_eq(
        &case.token_storage.get_token().unwrap().unwrap(),
        &replaced_token
    ));
}

#[rstest]
fn testSwitchUserThrowsAuthenticationExceptionIfNoCurrentToken(mut case: Case) {
    case.token_storage.set_token(None).unwrap();
    case.set_switch_user("username");
    let listener = case.listener(None, None, None);

    assert_exception(
        case.authenticate(&listener),
        "Symfony\\Component\\Security\\Core\\Exception\\AuthenticationCredentialsNotFoundException",
    );
}

#[rstest]
fn testSwitchUserStateless(mut case: Case) {
    let token = username_password_token(
        user("username", Some(""), &["ROLE_FOO"]),
        "key",
        &["ROLE_FOO"],
    );
    case.token_storage.set_token(Some(token.clone())).unwrap();
    case.set_switch_user("kuba");
    let access_decision_manager = Arc::new(MockAccessDecisionManager::returning(true));
    let user_checker = Arc::new(MockUserChecker::default());
    let listener = case
        .listener(
            None,
            Some(user_checker.clone()),
            Some(access_decision_manager.clone()),
        )
        .with_stateless(true);

    case.authenticate(&listener).unwrap();

    let (decided_token, attributes, subject) = access_decision_manager.once();
    assert!(Arc::ptr_eq(&decided_token, &token));
    assert_eq!(
        (attributes, subject),
        (
            vec![Value::from("ROLE_ALLOWED_TO_SWITCH")],
            "kuba".to_owned()
        )
    );
    assert_eq!(user_checker.once().get_user_identifier(), "kuba");
    assert!(is_username_password_token(&case.token_storage));
    assert!(!case.event.has_response());
}

#[rstest]
fn testSwitchUserRefreshesOriginalToken(mut case: Case) {
    let original_user = user("username", None, &[]);
    let refreshed_original_user = user("username", None, &[]);
    let user_provider = Arc::new(MockUserProvider::returning(&refreshed_original_user));
    let original_token = username_password_token(original_user.clone(), "key", &[]);
    case.token_storage
        .set_token(Some(switch_user_token(&original_token)))
        .unwrap();
    case.set_switch_user(SwitchUserListener::EXIT_VALUE);
    let token_users = Arc::new(Mutex::new(Vec::new()));
    let seen = token_users.clone();
    let (dispatcher, calls) = dispatcher(move |event| {
        seen.lock()
            .unwrap()
            .push(event.get_token().and_then(|token| token.get_user()));
    });
    let listener = case
        .listener(Some(user_provider.clone()), None, None)
        .with_dispatcher(Some(dispatcher));

    case.authenticate(&listener).unwrap();

    assert!(Arc::ptr_eq(&user_provider.once(), &original_user));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(Arc::ptr_eq(
        token_users.lock().unwrap()[0].as_ref().unwrap(),
        &refreshed_original_user
    ));
}

/// The path of the dedicated endpoint. Upstream has a mock of `HttpUtils`
/// say if a request is on it; here the request is, or is not.
const PATH: &str = "/impersonate";

/// A case whose request posts these parameters to the dedicated endpoint.
fn posting(parameters: PhpArray) -> Case {
    Case::handling(post_request(PATH, parameters))
}

impl Case {
    fn log_in(&self, roles: &[&str]) -> TokenRef {
        let token = username_password_token(user("username", Some(""), roles), "key", roles);
        self.token_storage.set_token(Some(token.clone())).unwrap();
        token
    }

    /// Stores a token that impersonates, and gives the original one.
    fn impersonate(&self) -> TokenRef {
        let original_token = username_password_token(user("username", Some(""), &[]), "key", &[]);
        self.token_storage
            .set_token(Some(switch_user_token(&original_token)))
            .unwrap();
        original_token
    }

    /// The listener, scoped to [`PATH`].
    fn path_listener(&self, granted: bool) -> SwitchUserListener {
        self.listener(
            None,
            None,
            Some(Arc::new(MockAccessDecisionManager::returning(granted))),
        )
        .with_path(Some(http_utils()), Some(PATH))
        .unwrap()
    }

    fn assert_impersonating(&self) {
        let token = self.token_storage.get_token().unwrap().unwrap();
        assert!(
            (&*token as &dyn php2rs_compatibility_tools::value::PhpObject)
                .downcast_ref::<SwitchUserToken>()
                .is_some()
        );
    }

    fn assert_logged_in_as(&self, token: &TokenRef) {
        let stored = self.token_storage.get_token().unwrap().unwrap();
        assert!(Arc::ptr_eq(&stored, token));
    }
}

#[rstest]
fn testHttpUtilsIsRequiredWhenPathIsSet(case: Case) {
    let result = case.listener(None, None, None).with_path(None, Some(PATH));

    let Err(e) = result else {
        panic!("InvalidArgumentException expected");
    };
    assert!(instance_of(&*e, "InvalidArgumentException"));
    assert_eq!(
        "A \"Symfony\\Component\\Security\\Http\\HttpUtils\" instance must be provided when the \"path\" option is set.",
        message_of(&*e).to_string_lossy()
    );
}

#[rstest]
fn testSupportsReturnsFalseWhenPathDoesNotMatch() {
    let case = Case::handling(post_request("/", php_array!["_switch_user" => "kuba"]));

    let supports = case.path_listener(false).supports(&case.request).unwrap();

    assert_eq!(Some(false), supports);
}

/// When scoped to a path, the listener only fires on a path match and reads
/// the target identity from the request body (as posted by a form).
#[rstest]
fn testSupportsReadsParameterFromRequestBodyWhenScopedToAPath() {
    let case = posting(php_array!["_switch_user" => "kuba"]);

    let supports = case.path_listener(false).supports(&case.request).unwrap();

    assert_eq!(Some(true), supports);
    let username = case
        .request
        .with(|r| r.attributes().get("_switch_user_username", Value::Null));
    assert_eq!(Value::from("kuba"), username);
}

#[rstest]
fn testSwitchUserViaPathRedirectsToTargetPath() {
    let mut case = posting(php_array!["_switch_user" => "kuba", "_target_path" => "/dashboard"]);
    let token = case.log_in(&["ROLE_FOO"]);
    let access_decision_manager = Arc::new(MockAccessDecisionManager::returning(true));
    let listener = case
        .listener(None, None, Some(access_decision_manager.clone()))
        .with_path(Some(http_utils()), Some(PATH))
        .unwrap();

    case.authenticate(&listener).unwrap();

    let (decided, attributes, _) = access_decision_manager.once();
    assert!(Arc::ptr_eq(&decided, &token));
    assert_eq!(vec![Value::from("ROLE_ALLOWED_TO_SWITCH")], attributes);
    case.assert_impersonating();
    assert_eq!(
        PhpString::from("http://localhost/dashboard"),
        case.target_url().0
    );
}

#[rstest]
fn testSwitchUserViaPathFallsBackToRootWhenNoTarget() {
    let mut case = posting(php_array!["_switch_user" => "kuba"]);
    case.log_in(&["ROLE_FOO"]);
    let listener = case.path_listener(true);

    case.authenticate(&listener).unwrap();

    assert_eq!(PhpString::from("http://localhost/"), case.target_url().0);
}

/// `HttpUtils` routes the target through `getUriForPath()`, keeping the
/// current host.
#[rstest]
fn testSwitchUserViaPathNeutralizesOpenRedirectTargetPath() {
    let mut case =
        posting(php_array!["_switch_user" => "kuba", "_target_path" => "//attacker.com"]);
    case.log_in(&["ROLE_FOO"]);
    let listener = case.path_listener(true);

    case.authenticate(&listener).unwrap();

    assert_eq!(
        PhpString::from("http://localhost//attacker.com"),
        case.target_url().0
    );
}

#[rstest]
#[case::with_the_base_url(Some("/app/dashboard?page=2"), "http://localhost/app/dashboard?page=2")]
#[case::without_the_base_url(Some("/dashboard"), "http://localhost/app/dashboard")]
#[case::two_slashes(Some("/app//example.com"), "http://localhost/app//example.com")]
#[case::target_route(None, "http://localhost/app/after-switch")]
fn testSwitchUserViaPathDoesNotRepeatTheBaseUrl(
    #[case] target_path: Option<&str>,
    #[case] expected_url: &str,
) {
    let mut parameters = php_array!["_switch_user" => "kuba"];
    if let Some(target_path) = target_path {
        parameters.insert("_target_path", Value::from(target_path));
    }
    let mut request = Request::create_with(
        "/app/impersonate",
        Create {
            method: Some("GET".into()),
            parameters,
            server: php_array![
                "SCRIPT_NAME" => "/app/index.php",
                "SCRIPT_FILENAME" => "index.php",
            ],
            ..Create::default()
        },
    )
    .unwrap();
    assert_eq!(PhpString::from("/app"), request.get_base_url().unwrap());
    let mut case = Case::handling(Handle::new(request));
    case.log_in(&["ROLE_FOO"]);
    let listener = case.path_listener(true).with_target_route(
        Some(Arc::new(StubGenerator("/app/after-switch"))),
        Some("whatever"),
    );

    case.authenticate(&listener).unwrap();

    assert_eq!(PhpString::from(expected_url), case.target_url().0);
}

impl Case {
    /// The switch is refused for its CSRF token.
    fn assert_csrf_token_refused(&mut self, manager: Arc<MockCsrfTokenManager>) {
        let listener =
            self.listener(None, None, None)
                .with_csrf(Some(manager), "_csrf_token", "switch_user");

        let e = self.authenticate(&listener).unwrap_err();

        let e = e.downcast_ref::<Error>().expect("a security-core error");
        assert!(e.is_a("Symfony\\Component\\Security\\Core\\Exception\\AccessDeniedException"));
        assert_eq!("Invalid CSRF token.", e.message);
    }

    fn set_query(&self, name: &str, value: &str) {
        self.request
            .with_mut(|r| r.query_mut().set(name, Value::from(value)).unwrap());
    }
}

/// The ids and values that the manager checked.
fn checked(manager: &MockCsrfTokenManager) -> Vec<(String, String)> {
    let tokens = manager.checked.lock().unwrap();
    tokens
        .iter()
        .map(|token| (token.get_id().to_owned(), token.get_value().to_owned()))
        .collect()
}

#[rstest]
fn testSwitchUserFailsWithMissingCsrfToken(mut case: Case) {
    case.log_in(&["ROLE_ALLOWED_TO_SWITCH"]);
    case.set_switch_user("kuba");
    let manager = MockCsrfTokenManager::returning(true);

    case.assert_csrf_token_refused(manager.clone());

    assert_eq!(0, checked(&manager).len());
}

#[rstest]
fn testSwitchUserFailsWithInvalidCsrfToken(mut case: Case) {
    case.log_in(&["ROLE_ALLOWED_TO_SWITCH"]);
    case.set_switch_user("kuba");
    case.set_query("_csrf_token", "invalid");
    let manager = MockCsrfTokenManager::returning(false);

    case.assert_csrf_token_refused(manager.clone());

    assert_eq!(
        vec![("switch_user".to_owned(), "invalid".to_owned())],
        checked(&manager)
    );
}

#[rstest]
fn testSwitchUserSucceedsWithValidCsrfToken(mut case: Case) {
    let token = case.log_in(&["ROLE_FOO"]);
    case.set_switch_user("kuba");
    case.set_query("_csrf_token", "valid");
    let manager = MockCsrfTokenManager::returning(true);
    let access_decision_manager = Arc::new(MockAccessDecisionManager::returning(true));
    let listener = case
        .listener(None, None, Some(access_decision_manager.clone()))
        .with_csrf(Some(manager.clone()), "_csrf_token", "switch_user");

    case.authenticate(&listener).unwrap();

    assert_eq!(
        vec![("switch_user".to_owned(), "valid".to_owned())],
        checked(&manager)
    );
    let (decided, attributes, _) = access_decision_manager.once();
    assert!(Arc::ptr_eq(&decided, &token));
    assert_eq!(vec![Value::from("ROLE_ALLOWED_TO_SWITCH")], attributes);
    case.assert_impersonating();
}

#[rstest]
fn testExitUserFailsWithInvalidCsrfToken(mut case: Case) {
    case.impersonate();
    case.set_switch_user(SwitchUserListener::EXIT_VALUE);
    let manager = MockCsrfTokenManager::returning(true);

    case.assert_csrf_token_refused(manager.clone());

    assert_eq!(0, checked(&manager).len());
}

#[rstest]
fn testCsrfTokenIsRemovedFromTheRedirectUrl() {
    let mut case = Case::handling(create_request(
        "/page?_switch_user=kuba&_csrf_token=T0K3N&keep=1",
        "GET",
        PhpArray::new(),
    ));
    case.log_in(&["ROLE_FOO"]);
    let listener = case
        .listener(
            None,
            None,
            Some(Arc::new(MockAccessDecisionManager::returning(true))),
        )
        .with_csrf(
            Some(MockCsrfTokenManager::returning(true)),
            "_csrf_token",
            "switch_user",
        );

    case.authenticate(&listener).unwrap();

    let query = case.request.with(|r| r.query().all().clone());
    assert_eq!(php_array!["keep" => "1"], query);
    assert_eq!(
        PhpString::from("http://localhost/page?keep=1"),
        case.target_url().0
    );
}

#[rstest]
fn testExitUserViaPathDoesNotRedirectToTargetRoute() {
    let mut case = posting(php_array!["_switch_user" => SwitchUserListener::EXIT_VALUE]);
    let original_token = case.impersonate();
    let listener = case
        .path_listener(false)
        .with_target_route(Some(Arc::new(StubGenerator(""))), Some("whatever"));

    case.authenticate(&listener).unwrap();

    assert_eq!(PhpString::from("http://localhost/"), case.target_url().0);
    case.assert_logged_in_as(&original_token);
}

#[rstest]
fn testExitUserViaPathRedirectsToTargetPath() {
    let mut case = posting(php_array![
        "_switch_user" => SwitchUserListener::EXIT_VALUE,
        "_target_path" => "/dashboard",
    ]);
    let original_token = case.impersonate();
    let listener = case.path_listener(false);

    case.authenticate(&listener).unwrap();

    assert_eq!(
        PhpString::from("http://localhost/dashboard"),
        case.target_url().0
    );
    case.assert_logged_in_as(&original_token);
}
