//! Port of `Tests/Firewall/ContextListenerTest.php`.
//!
//! The user providers PHPUnit mocks or the test file declares are
//! closures over [`TestProvider`]. Upstream checks the listener added to
//! the dispatcher by reflection on the closure; here the dispatcher's own
//! listeners are checked.
//!
//! Upstream: symfony/security-http Tests/Firewall/ContextListenerTest.php

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use php_value::serialize::{Classes, TryConstructor, serialize};
use php_value::{Handle, Key, Object, PhpArray, PhpObject, PhpString, Thrown, Value, php_array};
use psr_log::{Context, LogLevel, LoggerInterface};
use rstest::rstest;
use symfony_event_dispatcher::{EventDispatcher, ListenerIntrospectionInterface};
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;
use symfony_http_foundation::session::Session;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;
use symfony_http_kernel::event::{RequestEvent, ResponseEvent};
use symfony_http_kernel::exception::{Throwable, instance_of, message_of};
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelEvents};
use symfony_security_core::Error;
use symfony_security_core::authentication::token::storage::{
    TokenStorage, TokenStorageInterface, UsageTrackingTokenStorage,
};
use symfony_security_core::authentication::token::token_interface::{
    TOKEN_INTERFACE, TokenInterface, is_instance_of, register_token_class, token_value,
};
use symfony_security_core::authentication::token::{
    SwitchUserToken, TokenRef, UsernamePasswordToken,
};
use symfony_security_core::exception::Class;
use symfony_security_core::user::in_memory_user_provider::InMemoryUserProvider;
use symfony_security_core::user::user_interface::{user_of, user_value};
use symfony_security_core::user::user_provider_interface::UserProviderInterface;
use symfony_security_core::user::{InMemoryUser, UserRef};
use symfony_security_http::firewall::{ContextListener, FirewallListenerInterface};

use crate::common::kernel;
use crate::fixtures::{
    CUSTOM_USER, CustomUser, NullUserToken, allow_custom_user, allow_null_user_token,
};

const IN_MEMORY_USER: &str = "Symfony\\Component\\Security\\Core\\User\\InMemoryUser";
const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;

fn user(name: &str, password: &str) -> UserRef {
    InMemoryUser::new(Some(name), Some(password), Vec::new(), true)
        .unwrap()
        .into_ref()
}

fn session_named(name: &str) -> Arc<Session> {
    let storage = Arc::new(MockArraySessionStorage::new(name, None));
    Arc::new(Session::new(storage, None, None, None).unwrap())
}

fn session() -> Arc<Session> {
    session_named("MOCKSESSID")
}

/// `new Request()` with `$session`, and the session cookie set to `true`
/// when `previous`.
fn request_with(session: &Arc<Session>, previous: bool) -> RequestHandle {
    let mut request = Request::new(Parameters::default()).unwrap();
    request.set_session(session.clone());
    if previous {
        let name = session.get_name();
        request.cookies_mut().set(&name, Value::Bool(true)).unwrap();
    }
    Handle::new(request)
}

fn serialized(token: &TokenRef) -> Value {
    Value::String(serialize(&token_value(token)))
}

fn password_token(user: UserRef, firewall: &str, roles: &[&str]) -> TokenRef {
    let roles = roles.iter().map(|r| (*r).to_owned()).collect();
    UsernamePasswordToken::new(user, firewall, roles)
        .unwrap()
        .into_ref()
}

fn usage(session: &Session) -> i64 {
    session.get_usage_index().load(Ordering::SeqCst)
}

fn request_event(request: &RequestHandle) -> RequestEvent {
    RequestEvent::new(kernel(), request.clone(), Some(MAIN_REQUEST))
}

fn response_event(request: &RequestHandle) -> ResponseEvent {
    ResponseEvent::new(
        kernel(),
        request.clone(),
        MAIN_REQUEST,
        Handle::new(Response::default()),
        None,
    )
}

/// `UserProviderInterface::refreshUser()` as a closure.
type Refresh = Box<dyn Fn(&UserRef) -> Result<UserRef, Error> + Send + Sync>;

/// A user provider made of closures.
struct TestProvider {
    supports: Box<dyn Fn(&str) -> bool + Send + Sync>,
    refresh: Refresh,
}

impl UserProviderInterface for TestProvider {
    fn refresh_user(&self, user: &UserRef) -> Result<UserRef, Error> {
        (self.refresh)(user)
    }

    fn supports_class(&self, class: &str) -> bool {
        (self.supports)(class)
    }

    fn load_user_by_identifier(&self, _: &str) -> Result<UserRef, Error> {
        Err(Error::new(Class::UserNotFound(None), ""))
    }
}

/// `new NotSupportingUserProvider($throwsUnsupportedException)`.
fn not_supporting(throws_unsupported: bool) -> Arc<dyn UserProviderInterface> {
    Arc::new(TestProvider {
        supports: Box::new(|_| false),
        refresh: Box::new(move |user| {
            if throws_unsupported {
                Err(Error::new(Class::UnsupportedUser, ""))
            } else {
                Ok(Arc::clone(user))
            }
        }),
    })
}

/// `new SupportingUserProvider($refreshedUser)`.
fn supporting(refreshed_user: Option<UserRef>) -> Arc<dyn UserProviderInterface> {
    Arc::new(TestProvider {
        supports: Box::new(|class| class == IN_MEMORY_USER),
        refresh: Box::new(move |user| {
            if user.class() != IN_MEMORY_USER && !user.instance_of(IN_MEMORY_USER) {
                return Err(Error::new(Class::UnsupportedUser, ""));
            }
            refreshed_user
                .clone()
                .ok_or_else(|| Error::new(Class::UserNotFound(None), ""))
        }),
    })
}

/// `handleEventWithPreviousSession($userProviders, $user)`.
fn handle_event_with_previous_session(
    user_providers: Vec<Arc<dyn UserProviderInterface>>,
    user: Option<UserRef>,
) -> Result<Arc<UsageTrackingTokenStorage>, Throwable> {
    let has_user = user.is_some();
    let token_user = user.unwrap_or_else(|| self::user("foo", "bar"));
    let session = session();
    let token = password_token(token_user, "context_key", &["ROLE_USER"]);
    session
        .set("_security_context_key", serialized(&token))
        .unwrap();
    let request = request_with(&session, true);
    let request_stack = RequestStack::default();
    request_stack.push(request.clone());

    let mut usage_index = usage(&session);
    let token_storage = Arc::new(UsageTrackingTokenStorage::new(
        Arc::new(TokenStorage::new()),
        request_stack,
    ));
    let tracker = token_storage.clone();
    let listener = ContextListener::new(
        token_storage.clone(),
        user_providers,
        "context_key",
        None,
        None,
        None,
        Some(Arc::new(move || tracker.enable_usage_tracking())),
    )?
    .with_classes(allow_custom_user);
    listener.authenticate(&mut request_event(&request))?;

    if has_user {
        usage_index += 1;
    }
    assert_eq!(usage_index, usage(&session));
    token_storage.get_token().unwrap();
    assert_eq!(1 + usage_index, usage(&session));

    Ok(token_storage)
}

fn same_user(token: Option<TokenRef>, user: &UserRef) -> bool {
    token
        .and_then(|t| t.get_user())
        .is_some_and(|u| Arc::ptr_eq(&u, user))
}

#[test]
fn testItRequiresContextKey() {
    let Err(e) = ContextListener::new(
        Arc::new(TokenStorage::new()),
        Vec::new(),
        "",
        None,
        None,
        None,
        None,
    ) else {
        panic!("an exception");
    };
    assert!(instance_of(&*e, "InvalidArgumentException"));
    assert!(
        String::from_utf8_lossy(message_of(&*e).as_bytes())
            .contains("$contextKey must not be empty")
    );
}

#[test]
fn testTokenReturnsNullUser() {
    let token_storage = Arc::new(TokenStorage::new());
    token_storage
        .set_token(Some(NullUserToken::new_ref()))
        .unwrap();

    let session = session();
    let token = token_storage.get_token().unwrap().unwrap();
    session
        .set("_security_context_key", serialized(&token))
        .unwrap();
    let request = request_with(&session, true);

    let listener = ContextListener::new(
        token_storage,
        Vec::new(),
        "context_key",
        None,
        None,
        None,
        None,
    )
    .unwrap()
    .with_classes(allow_null_user_token);

    let Err(e) = listener.authenticate(&mut request_event(&request)) else {
        panic!("an exception");
    };
    assert!(instance_of(&*e, "UnexpectedValueException"));
    assert_eq!(
        String::from_utf8_lossy(message_of(&*e).as_bytes()),
        "Cannot authenticate a \"Symfony\\Component\\Security\\Http\\Tests\\Fixtures\\NullUserToken\" token because it doesn't store a user."
    );
}

/// `runSessionOnKernelResponse($newToken, $original)`.
fn run_session_on_kernel_response(
    new_token: Option<TokenRef>,
    original: Option<&str>,
) -> Arc<Session> {
    let session = session();
    let request = request_with(&session, false);
    request.with_mut(|r| {
        r.attributes_mut()
            .set("_security_firewall_run", Value::from("_security_session"));
    });
    let request_stack = RequestStack::default();
    request_stack.push(request.clone());

    if let Some(original) = original {
        session
            .set("_security_session", Value::from(original))
            .unwrap();
    }

    let token_storage = Arc::new(UsageTrackingTokenStorage::new(
        Arc::new(TokenStorage::new()),
        request_stack,
    ));
    token_storage.set_token(new_token).unwrap();

    request
        .with_mut(|r| r.cookies_mut().set("MOCKSESSID", Value::Bool(true)))
        .unwrap();
    let session_id = session.get_id();
    let usage_index = usage(&session);

    let tracker = token_storage.clone();
    let listener = ContextListener::new(
        token_storage,
        Vec::new(),
        "session",
        None,
        Some(Arc::new(EventDispatcher::new())),
        None,
        Some(Arc::new(move || tracker.enable_usage_tracking())),
    )
    .unwrap();
    listener
        .on_kernel_response(&response_event(&request))
        .unwrap();

    if session.get_id() == session_id {
        assert_eq!(usage_index, usage(&session));
    } else {
        assert_ne!(usage_index, usage(&session));
    }

    session
}

/// The token the session holds, unserialized.
fn stored_token(session: &Session) -> TokenRef {
    let Value::String(data) = session.get("_security_session", Value::Null).unwrap() else {
        panic!("a serialized token");
    };
    let value = symfony_security_core::php::unserialize(
        data.as_bytes(),
        &php_value::serialize::Classes::default(),
    )
    .unwrap()
    .unwrap();
    symfony_security_core::php::unserialized_token(&value).unwrap()
}

#[test]
fn testOnKernelResponseWillAddSession() {
    let session = run_session_on_kernel_response(
        Some(password_token(
            user("test1", "pass1"),
            "phpunit",
            &["ROLE_USER"],
        )),
        None,
    );
    let token = stored_token(&session);
    assert!(is_instance_of(
        &*token,
        "Symfony\\Component\\Security\\Core\\Authentication\\Token\\UsernamePasswordToken"
    ));
    assert_eq!(token.get_user_identifier(), "test1");
}

#[test]
fn testOnKernelResponseWillReplaceSession() {
    let session = run_session_on_kernel_response(
        Some(password_token(
            user("test1", "pass1"),
            "phpunit",
            &["ROLE_USER"],
        )),
        Some("C:10:\"serialized\""),
    );
    let token = stored_token(&session);
    assert!(is_instance_of(
        &*token,
        "Symfony\\Component\\Security\\Core\\Authentication\\Token\\UsernamePasswordToken"
    ));
    assert_eq!(token.get_user_identifier(), "test1");
}

#[test]
fn testOnKernelResponseWillRemoveSession() {
    let session = run_session_on_kernel_response(None, Some("C:10:\"serialized\""));
    assert!(!session.has("_security_session").unwrap());
}

#[test]
fn testOnKernelResponseWithoutSession() {
    let token_storage = Arc::new(TokenStorage::new());
    token_storage
        .set_token(Some(password_token(
            user("test1", "pass1"),
            "phpunit",
            &["ROLE_USER"],
        )))
        .unwrap();
    let session = session();
    let request = request_with(&session, false);
    request.with_mut(|r| {
        r.attributes_mut()
            .set("_security_firewall_run", Value::from("_security_session"));
    });

    let listener = ContextListener::new(
        token_storage,
        Vec::new(),
        "session",
        None,
        Some(Arc::new(EventDispatcher::new())),
        None,
        None,
    )
    .unwrap();
    listener
        .on_kernel_response(&response_event(&request))
        .unwrap();

    assert!(session.is_started());
}

#[test]
fn testOnKernelResponseWithoutSessionNorToken() {
    let session = session();
    let request = request_with(&session, false);

    let listener = ContextListener::new(
        Arc::new(TokenStorage::new()),
        Vec::new(),
        "session",
        None,
        Some(Arc::new(EventDispatcher::new())),
        None,
        None,
    )
    .unwrap();
    listener
        .on_kernel_response(&response_event(&request))
        .unwrap();

    assert!(!session.is_started());
}

/// `createMock(TokenStorageInterface::class)` recording `setToken()`.
#[derive(Default)]
struct RecordingTokenStorage {
    set: Mutex<Vec<Option<TokenRef>>>,
}

impl TokenStorageInterface for RecordingTokenStorage {
    fn get_token(&self) -> Result<Option<TokenRef>, Error> {
        Ok(None)
    }

    fn set_token(&self, token: Option<TokenRef>) -> Result<(), Error> {
        self.set.lock().unwrap().push(token);
        Ok(())
    }
}

#[rstest]
#[case::foo(Value::from("foo"))]
#[case::not_found(Value::from("O:8:\"NotFound\":0:{}"))]
#[case::incomplete_class(Value::from("O:22:\"__PHP_Incomplete_Class\":0:{}"))]
#[case::serialized_null(Value::from("N;"))]
#[case::null(Value::Null)]
fn testInvalidTokenInSession(#[case] token: Value) {
    let token_storage = Arc::new(RecordingTokenStorage::default());
    let session = session_named("SESSIONNAME");
    session.set("_security_key123", token).unwrap();
    let request = request_with(&session, true);

    let listener = ContextListener::new(
        token_storage.clone(),
        Vec::new(),
        "key123",
        None,
        None,
        None,
        None,
    )
    .unwrap();
    listener.authenticate(&mut request_event(&request)).unwrap();

    let set = token_storage.set.lock().unwrap();
    assert_eq!(set.len(), 1);
    assert!(set[0].is_none());
}

/// A logger keeping the contexts of its warnings, without `exception`.
#[derive(Default)]
struct WarningLogger {
    logged: Mutex<Vec<Context>>,
}

impl LoggerInterface for WarningLogger {
    fn log(&self, level: LogLevel, _message: &str, context: Context) {
        if level == LogLevel::Warning {
            let context = context
                .into_iter()
                .filter(|(key, _)| key != "exception")
                .collect();
            self.logged.lock().unwrap().push(context);
        }
    }
}

#[rstest]
#[case::not_unserializable("O:8:\"NotFound\":1:{s:8:\"password\";s:11:\"$2y$13$hash\";}")]
#[case::not_a_token("a:1:{s:8:\"password\";s:11:\"$2y$13$hash\";}")]
fn testInvalidTokenInSessionIsNotCopiedIntoTheLogs(#[case] session_value: &str) {
    let session = session_named("SESSIONNAME");
    session
        .set("_security_key123", Value::from(session_value))
        .unwrap();
    let request = request_with(&session, true);
    let logger = Arc::new(WarningLogger::default());

    let listener = ContextListener::new(
        Arc::new(TokenStorage::new()),
        Vec::new(),
        "key123",
        Some(logger.clone()),
        None,
        None,
        None,
    )
    .unwrap();
    listener.authenticate(&mut request_event(&request)).unwrap();

    let logged = logger.logged.lock().unwrap();
    assert_eq!(logged.len(), 1);
    assert!(!format!("{logged:?}").contains("$2y$13$hash"));
}

#[test]
fn testHandleAddsKernelResponseListener() {
    let dispatcher = Arc::new(EventDispatcher::new());
    let listener = ContextListener::new(
        Arc::new(TokenStorage::new()),
        Vec::new(),
        "key123",
        None,
        Some(dispatcher.clone()),
        None,
        None,
    )
    .unwrap();
    let request = Handle::new(Request::new(Parameters::default()).unwrap());

    listener.authenticate(&mut request_event(&request)).unwrap();

    let listeners = dispatcher.get_listeners(KernelEvents::RESPONSE);
    assert_eq!(listeners.len(), 1);
    assert_eq!(listeners[0].method_name(), Some("onKernelResponse"));
}

#[test]
fn testOnKernelResponseListenerRemovesItself() {
    let session = session_named("SESSIONNAME");
    let dispatcher = Arc::new(EventDispatcher::new());
    let listener = ContextListener::new(
        Arc::new(TokenStorage::new()),
        Vec::new(),
        "key123",
        None,
        Some(dispatcher.clone()),
        None,
        None,
    )
    .unwrap();
    let request = request_with(&session, false);
    request.with_mut(|r| {
        r.attributes_mut()
            .set("_security_firewall_run", Value::from("_security_key123"));
    });
    listener
        .authenticate(&mut request_event(&Handle::new(
            Request::new(Parameters::default()).unwrap(),
        )))
        .unwrap();
    assert_eq!(dispatcher.get_listeners(KernelEvents::RESPONSE).len(), 1);

    listener
        .on_kernel_response(&response_event(&request))
        .unwrap();

    assert_eq!(dispatcher.get_listeners(KernelEvents::RESPONSE).len(), 0);
}

#[test]
fn testHandleRemovesTokenIfNoPreviousSessionWasFound() {
    let token_storage = Arc::new(RecordingTokenStorage::default());
    let request = Handle::new(Request::new(Parameters::default()).unwrap());

    let listener = ContextListener::new(
        token_storage.clone(),
        Vec::new(),
        "key123",
        None,
        None,
        None,
        None,
    )
    .unwrap();
    listener.authenticate(&mut request_event(&request)).unwrap();

    let set = token_storage.set.lock().unwrap();
    assert_eq!(set.len(), 1);
    assert!(set[0].is_none());
}

#[test]
fn testIfTokenIsDeauthenticated() {
    let refreshed_user = user("foobar", "baz");
    let token_storage = handle_event_with_previous_session(
        vec![
            not_supporting(true),
            not_supporting(false),
            supporting(Some(refreshed_user)),
        ],
        None,
    )
    .unwrap();
    assert!(token_storage.get_token().unwrap().is_none());
}

#[test]
fn testTokenIsNotDeauthenticatedOnUserChangeIfNotAnInstanceOfAbstractToken() {
    let token_storage = Arc::new(TokenStorage::new());
    let refreshed_user = user("changed", "baz");

    let token = CustomToken::new_ref(user("original", "foo"), &["ROLE_FOO"]);

    let session = session();
    session
        .set("_security_context_key", serialized(&token))
        .unwrap();
    let request = request_with(&session, true);

    let listener = ContextListener::new(
        token_storage.clone(),
        vec![
            not_supporting(true),
            not_supporting(false),
            supporting(Some(refreshed_user.clone())),
        ],
        "context_key",
        None,
        None,
        None,
        None,
    )
    .unwrap()
    .with_classes(allow_custom_token);
    listener.authenticate(&mut request_event(&request)).unwrap();

    let token = token_storage.get_token().unwrap();
    assert!(
        token
            .as_deref()
            .is_some_and(|t| is_instance_of(t, CUSTOM_TOKEN))
    );
    assert!(same_user(token, &refreshed_user));
}

#[test]
fn testIfTokenIsNotDeauthenticated() {
    let bad_refreshed_user = user("foobar", "baz");
    let good_refreshed_user = user("foobar", "bar");
    let token_storage = handle_event_with_previous_session(
        vec![
            supporting(Some(bad_refreshed_user)),
            supporting(Some(good_refreshed_user.clone())),
        ],
        Some(good_refreshed_user.clone()),
    )
    .unwrap();
    assert!(same_user(
        token_storage.get_token().unwrap(),
        &good_refreshed_user
    ));
}

/// A session with `$token` under `_security_context_key`, its request
/// having the session cookie.
fn previous_session_request(token: &TokenRef) -> RequestHandle {
    let session = session();
    session
        .set("_security_context_key", serialized(token))
        .unwrap();
    request_with(&session, true)
}

fn authenticate(
    providers: Vec<Arc<dyn UserProviderInterface>>,
    request: &RequestHandle,
) -> Arc<TokenStorage> {
    let token_storage = Arc::new(TokenStorage::new());
    let listener = ContextListener::new(
        token_storage.clone(),
        providers,
        "context_key",
        None,
        None,
        None,
        None,
    )
    .unwrap()
    .with_classes(allow_custom_user);
    listener.authenticate(&mut request_event(request)).unwrap();
    token_storage
}

fn switch_user_token(user: UserRef, roles: &[&str], original: TokenRef) -> TokenRef {
    let roles = roles.iter().map(|r| (*r).to_owned()).collect();
    Arc::new(SwitchUserToken::new(user, "context_key", roles, original, None).unwrap())
}

#[test]
fn testSwitchUserTokenIsNotDeauthenticated() {
    let impersonated = CustomUser::new_ref("user", &["ROLE_USER"], Some("pass"), Some(false));
    let impersonator = CustomUser::new_ref(
        "admin",
        &["ROLE_ADMIN", "ROLE_ALLOWED_TO_SWITCH"],
        Some("pass"),
        Some(false),
    );
    let original_token = password_token(
        impersonator.clone(),
        "context_key",
        &["ROLE_ADMIN", "ROLE_ALLOWED_TO_SWITCH"],
    );
    let token = switch_user_token(impersonated.clone(), &["ROLE_USER"], original_token);
    let request = previous_session_request(&token);

    let (a, b) = (impersonated.clone(), impersonator.clone());
    let provider: Arc<dyn UserProviderInterface> = Arc::new(TestProvider {
        supports: Box::new(|class| class == CUSTOM_USER),
        refresh: Box::new(move |user| {
            Ok(if b.get_user_identifier() == user.get_user_identifier() {
                b.clone()
            } else {
                a.clone()
            })
        }),
    });
    let token_storage = authenticate(vec![provider], &request);

    let token = token_storage.get_token().unwrap().unwrap();
    assert!(is_instance_of(
        &*token,
        "Symfony\\Component\\Security\\Core\\Authentication\\Token\\SwitchUserToken"
    ));
    assert!(same_user(Some(token), &impersonated));
}

/// `RefreshTrackingUserProvider`: an `InMemoryUserProvider` recording
/// the identifiers it refreshes.
struct RefreshTrackingUserProvider {
    inner: InMemoryUserProvider,
    refreshed_identifiers: Mutex<Vec<String>>,
}

impl UserProviderInterface for RefreshTrackingUserProvider {
    fn refresh_user(&self, user: &UserRef) -> Result<UserRef, Error> {
        self.refreshed_identifiers
            .lock()
            .unwrap()
            .push(user.get_user_identifier());
        self.inner.refresh_user(user)
    }

    fn supports_class(&self, class: &str) -> bool {
        self.inner.supports_class(class)
    }

    fn load_user_by_identifier(&self, identifier: &str) -> Result<UserRef, Error> {
        self.inner.load_user_by_identifier(identifier)
    }
}

fn in_memory(name: &str, password: &str, roles: &[&str]) -> UserRef {
    let roles = roles.iter().map(|r| (*r).to_owned()).collect();
    InMemoryUser::new(Some(name), Some(password), roles, true)
        .unwrap()
        .into_ref()
}

/// The `SwitchUserToken` of `user` impersonated by `admin`.
fn impersonation_request() -> RequestHandle {
    let original_token = password_token(
        in_memory("admin", "admin-pass", &["ROLE_ADMIN"]),
        "context_key",
        &["ROLE_ADMIN"],
    );
    let token = switch_user_token(
        in_memory("user", "user-pass", &["ROLE_USER"]),
        &["ROLE_USER", "ROLE_PREVIOUS_ADMIN"],
        original_token,
    );
    previous_session_request(&token)
}

#[test]
fn testImpersonatorIsRefreshed() {
    let user_provider = Arc::new(RefreshTrackingUserProvider {
        inner: InMemoryUserProvider::new(&php_array! {
            "admin" => php_array! { "password" => "admin-pass", "roles" => php_array!["ROLE_ADMIN"] },
            "user" => php_array! { "password" => "user-pass", "roles" => php_array!["ROLE_USER"] },
        })
        .unwrap(),
        refreshed_identifiers: Mutex::default(),
    });

    let token_storage = authenticate(vec![user_provider.clone()], &impersonation_request());

    assert_eq!(
        *user_provider.refreshed_identifiers.lock().unwrap(),
        ["admin", "user"]
    );
    let token = token_storage.get_token().unwrap().unwrap();
    let switch = (&*token as &dyn php_value::PhpObject)
        .downcast_ref::<SwitchUserToken>()
        .unwrap();
    assert_eq!(token.get_user_identifier(), "user");
    assert_eq!(switch.get_original_token().get_user_identifier(), "admin");
}

#[test]
fn testTokenIsDeauthenticatedWhenImpersonatorHasChanged() {
    let user_provider = Arc::new(
        InMemoryUserProvider::new(&php_array! {
            "admin" => php_array! { "password" => "admin-pass", "roles" => php_array!["ROLE_ADMIN"], "enabled" => false },
            "user" => php_array! { "password" => "user-pass", "roles" => php_array!["ROLE_USER"] },
        })
        .unwrap(),
    );

    let token_storage = authenticate(vec![user_provider], &impersonation_request());

    assert!(token_storage.get_token().unwrap().is_none());
}

#[test]
fn testTryAllUserProvidersUntilASupportingUserProviderIsFound() {
    let refreshed_user = user("foobar", "baz");
    let token_storage = handle_event_with_previous_session(
        vec![
            not_supporting(true),
            not_supporting(false),
            supporting(Some(refreshed_user.clone())),
        ],
        Some(refreshed_user.clone()),
    )
    .unwrap();
    assert!(same_user(
        token_storage.get_token().unwrap(),
        &refreshed_user
    ));
}

#[test]
fn testNextSupportingUserProviderIsTriedIfPreviousSupportingUserProviderDidNotLoadTheUser() {
    let refreshed_user = user("foobar", "baz");
    let token_storage = handle_event_with_previous_session(
        vec![
            not_supporting(true),
            not_supporting(false),
            supporting(Some(refreshed_user.clone())),
        ],
        Some(refreshed_user.clone()),
    )
    .unwrap();
    assert!(same_user(
        token_storage.get_token().unwrap(),
        &refreshed_user
    ));
}

#[test]
fn testTokenIsSetToNullIfNoUserWasLoadedByTheRegisteredUserProviders() {
    let token_storage = handle_event_with_previous_session(
        vec![
            not_supporting(true),
            not_supporting(false),
            supporting(None),
        ],
        None,
    )
    .unwrap();
    assert!(token_storage.get_token().unwrap().is_none());
}

#[test]
fn testRuntimeExceptionIsThrownIfNoSupportingUserProviderWasRegistered() {
    let Err(e) =
        handle_event_with_previous_session(vec![not_supporting(false), not_supporting(true)], None)
    else {
        panic!("an exception");
    };
    assert!(instance_of(&*e, "RuntimeException"));
}

#[test]
fn testAcceptsProvidersAsTraversable() {
    // an iterable of providers is a Vec here
    let refreshed_user = user("foobar", "baz");
    let token_storage = handle_event_with_previous_session(
        vec![
            not_supporting(true),
            not_supporting(false),
            supporting(Some(refreshed_user.clone())),
        ],
        Some(refreshed_user.clone()),
    )
    .unwrap();
    assert!(same_user(
        token_storage.get_token().unwrap(),
        &refreshed_user
    ));
}

#[test]
fn testWithPreviousNotStartedSession() {
    let session = session();
    let request = request_with(&session, true);
    let usage_index = usage(&session);
    let token_storage = Arc::new(TokenStorage::new());
    let reader = token_storage.clone();

    let listener = ContextListener::new(
        token_storage,
        Vec::new(),
        "context_key",
        None,
        None,
        None,
        Some(Arc::new(move || {
            reader.get_token().unwrap();
        })),
    )
    .unwrap();
    listener.authenticate(&mut request_event(&request)).unwrap();

    assert_eq!(usage_index, usage(&session));
}

#[test]
fn testSessionIsNotReported() {
    let storage = Arc::new(MockArraySessionStorage::new("MOCKSESSID", None));
    let session = Arc::new(
        Session::new(
            storage,
            None,
            None,
            Some(Arc::new(|| panic!("This should not be called"))),
        )
        .unwrap(),
    );
    let request = request_with(&session, true);
    let token_storage = Arc::new(TokenStorage::new());
    let reader = token_storage.clone();

    let listener = ContextListener::new(
        token_storage,
        Vec::new(),
        "context_key",
        None,
        None,
        None,
        Some(Arc::new(move || {
            reader.get_token().unwrap();
        })),
    )
    .unwrap();
    listener.authenticate(&mut request_event(&request)).unwrap();
    listener
        .on_kernel_response(&response_event(&request))
        .unwrap();
}

#[test]
fn testOnKernelResponseRemoveListener() {
    let token_storage = Arc::new(TokenStorage::new());
    token_storage
        .set_token(Some(password_token(
            user("test1", "pass1"),
            "phpunit",
            &["ROLE_USER"],
        )))
        .unwrap();
    let session = session();
    let request = request_with(&session, false);
    request.with_mut(|r| {
        r.attributes_mut()
            .set("_security_firewall_run", Value::from("_security_session"));
    });
    let dispatcher = Arc::new(EventDispatcher::new());
    let reader = token_storage.clone();

    let listener = ContextListener::new(
        token_storage,
        Vec::new(),
        "session",
        None,
        Some(dispatcher.clone()),
        None,
        Some(Arc::new(move || {
            reader.get_token().unwrap();
        })),
    )
    .unwrap();
    assert!(!dispatcher.has_listeners(None));

    listener.authenticate(&mut request_event(&request)).unwrap();
    assert!(dispatcher.has_listeners(None));

    listener
        .on_kernel_response(&response_event(&request))
        .unwrap();
    assert!(!dispatcher.has_listeners(None));
}

#[rstest]
#[case::hashed(Some(true), Some("pass"))]
#[case::not_kept(Some(false), Some("pass"))]
#[case::kept(None, Some("pass"))]
#[case::hashed_null(Some(true), None)]
fn testNullOrHashedPasswordInSessionDoesntInvalidateTheToken(
    #[case] hash_password: Option<bool>,
    #[case] password: Option<&str>,
) {
    let user = CustomUser::new_ref("user", &["ROLE_USER"], password, hash_password);
    let calls = Arc::new(Mutex::new((0, 0)));
    let (supports_calls, refresh_calls, refreshed) = (calls.clone(), calls.clone(), user.clone());
    let user_provider: Arc<dyn UserProviderInterface> = Arc::new(TestProvider {
        supports: Box::new(move |class| {
            assert_eq!(class, CUSTOM_USER);
            supports_calls.lock().unwrap().0 += 1;
            true
        }),
        refresh: Box::new(move |_| {
            refresh_calls.lock().unwrap().1 += 1;
            Ok(refreshed.clone())
        }),
    });

    let token_storage =
        handle_event_with_previous_session(vec![user_provider], Some(user.clone())).unwrap();

    assert_eq!(*calls.lock().unwrap(), (1, 1));
    let token = token_storage.get_token().unwrap();
    assert!(token.as_ref().is_some_and(|t| is_instance_of(
        &**t,
        "Symfony\\Component\\Security\\Core\\Authentication\\Token\\UsernamePasswordToken"
    )));
    assert!(same_user(token, &user));
}

#[rstest]
#[case::other(Some("other"))]
#[case::null(None)]
fn testHashedPasswordInSessionInvalidatesTheTokenWhenThePasswordChanged(
    #[case] refreshed_password: Option<&str>,
) {
    let user = CustomUser::new_ref("user", &["ROLE_USER"], Some("pass"), Some(true));
    let refreshed = CustomUser::new_ref("user", &["ROLE_USER"], refreshed_password, Some(true));
    let user_provider: Arc<dyn UserProviderInterface> = Arc::new(TestProvider {
        supports: Box::new(|_| true),
        refresh: Box::new(move |_| Ok(refreshed.clone())),
    });
    let token = password_token(user, "context_key", &["ROLE_USER"]);

    let token_storage = authenticate(vec![user_provider], &previous_session_request(&token));

    assert!(token_storage.get_token().unwrap().is_none());
}

#[test]
fn crc32c_is_php_hash_crc32c() {
    // the check value of CRC-32C
    assert_eq!(
        symfony_security_http::firewall::context_listener::crc32c_hex(b"123456789"),
        "e3069283"
    );
    let _: PhpString = PhpString::from("");
}

/// `CustomToken::class`.
const CUSTOM_TOKEN: &str = "Symfony\\Component\\Security\\Http\\Tests\\Firewall\\CustomToken";

/// `class CustomToken implements TokenInterface` (not an `AbstractToken`).
#[derive(Debug)]
struct CustomToken {
    user: Mutex<UserRef>,
    roles: Vec<String>,
}

impl CustomToken {
    /// `new CustomToken($user, $roles)`.
    fn new_ref(user: UserRef, roles: &[&str]) -> TokenRef {
        register_token_class::<Self>();
        Arc::new(Self {
            user: Mutex::new(user),
            roles: roles.iter().map(|r| (*r).to_owned()).collect(),
        })
    }

    fn user(&self) -> UserRef {
        Arc::clone(&self.user.lock().unwrap())
    }
}

impl TokenInterface for CustomToken {
    fn to_string(&self) -> String {
        self.user().get_user_identifier()
    }

    fn get_user_identifier(&self) -> String {
        self.user().get_user_identifier()
    }

    fn get_role_names(&self) -> Vec<String> {
        self.roles.clone()
    }

    fn get_user(&self) -> Option<UserRef> {
        Some(self.user())
    }

    fn set_user(&self, user: UserRef) -> Result<(), Error> {
        *self.user.lock().unwrap() = user;
        Ok(())
    }

    fn get_attributes(&self) -> PhpArray {
        PhpArray::new()
    }

    fn set_attributes(&self, _: PhpArray) -> Result<(), Error> {
        Ok(())
    }

    fn has_attribute(&self, _: &str) -> bool {
        false
    }

    fn get_attribute(&self, _: &str) -> Result<Value, Error> {
        Ok(Value::Null)
    }

    fn set_attribute(&self, _: &str, _: Value) -> Result<(), Error> {
        Ok(())
    }

    /// `[$this->user, $this->roles]`.
    fn serialize_data(&self) -> PhpArray {
        PhpArray::list([
            user_value(&self.user()),
            Value::Array(PhpArray::list(
                self.roles.iter().map(|r| Value::from(r.as_str())),
            )),
        ])
    }
}

impl PhpObject for CustomToken {
    fn class(&self) -> &str {
        CUSTOM_TOKEN
    }

    fn properties(&self) -> PhpArray {
        TokenInterface::serialize_data(self)
    }

    fn instance_of(&self, class: &str) -> bool {
        [CUSTOM_TOKEN, TOKEN_INTERFACE]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }
}

/// Lets `unserialize()` create `CustomToken`s (`__unserialize()`).
fn allow_custom_token(classes: &mut Classes) {
    let constructor: TryConstructor = Arc::new(|data: PhpArray| {
        register_token_class::<CustomToken>();
        let user = data.get(&Key::Int(0)).and_then(user_of).ok_or_else(|| {
            Thrown::new("TypeError", PhpString::from("Cannot assign the user"), 0)
        })?;
        let roles = match data.get(&Key::Int(1)) {
            Some(Value::Array(roles)) => roles
                .values()
                .map(|r| match r {
                    Value::String(s) => s.to_string_lossy().into_owned(),
                    _ => String::new(),
                })
                .collect(),
            _ => Vec::new(),
        };
        Ok(Arc::new(CustomToken {
            user: Mutex::new(user),
            roles,
        }) as Object)
    });
    classes.allow_with_try(CUSTOM_TOKEN, constructor);
}
