//! Port of `Tests/Firewall/ContextListenerTest.php`.
//!
//! The user providers PHPUnit mocks or the test file declares are
//! closures over [`TestProvider`].
//!
//! Upstream: symfony/security-http Tests/Firewall/ContextListenerTest.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::serialize::{Classes, TryConstructor, serialize};
use php2rs_compatibility_tools::value::{
    Handle, Key, Object, PhpArray, PhpObject, PhpString, Thrown, Value, php_array,
};
use php2rs_rustfony_security_http::authenticator::token::PostAuthenticationToken;
use php2rs_rustfony_security_http::event::{CheckRefreshedUserEvent, TokenDeauthenticatedEvent};
use php2rs_rustfony_security_http::firewall::context_listener::SessionTrackerEnabler;
use php2rs_rustfony_security_http::firewall::{ContextListener, FirewallListenerInterface};
use psr_log::{Context, LogLevel, LoggerInterface};
use rstest::rstest;
use symfony_event_dispatcher::{
    EventDispatcher, EventDispatcherInterface, Listener, ListenerIntrospectionInterface,
};
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;
use symfony_http_foundation::session::Session;
use symfony_http_foundation::session::session_bag_interface::SessionBagInterface;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_foundation::session::storage::metadata_bag::MetadataBag;
use symfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;
use symfony_http_foundation::session::storage::session_storage_interface::SessionStorageInterface;
use symfony_http_kernel::event::{RequestEvent, ResponseEvent};
use symfony_http_kernel::exception::{Throwable, instance_of, message_of};
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::storage::{
    TokenStorage, TokenStorageInterface, UsageTrackingTokenStorage,
};
use symfony_security_core::authentication::token::token_interface::{
    TOKEN_INTERFACE, TokenInterface, is_instance_of, register_token_class, token_value,
};
use symfony_security_core::authentication::token::{
    RememberMeToken, SwitchUserToken, TokenRef, UsernamePasswordToken,
};
use symfony_security_core::exception::Class;
use symfony_security_core::user::in_memory_user_provider::InMemoryUserProvider;
use symfony_security_core::user::user_interface::{user_of, user_value};
use symfony_security_core::user::user_provider_interface::UserProviderInterface;
use symfony_security_core::user::{InMemoryUser, UserRef};

use crate::common::kernel;
use crate::fixtures::{
    CUSTOM_USER, CustomUser, NullUserToken, allow_custom_user, allow_null_user_token,
};

const IN_MEMORY_USER: &str = "Symfony\\Component\\Security\\Core\\User\\InMemoryUser";
const SUPPORTING_USER_PROVIDER: &str =
    "Symfony\\Component\\Security\\Http\\Tests\\Firewall\\SupportingUserProvider";
const NOT_SUPPORTING_USER_PROVIDER: &str =
    "Symfony\\Component\\Security\\Http\\Tests\\Firewall\\NotSupportingUserProvider";
const STUB_USER_PROVIDER: &str = "UserProviderInterface@anonymous";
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
    class: &'static str,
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

    fn class(&self) -> &'static str {
        self.class
    }

    fn load_user_by_identifier(&self, _: &str) -> Result<UserRef, Error> {
        Err(Error::new(Class::UserNotFound(None), ""))
    }
}

/// `new NotSupportingUserProvider($throwsUnsupportedException)`.
fn not_supporting(throws_unsupported: bool) -> Arc<dyn UserProviderInterface> {
    Arc::new(TestProvider {
        class: NOT_SUPPORTING_USER_PROVIDER,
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
        class: SUPPORTING_USER_PROVIDER,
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
    unserialized(&session.get("_security_session", Value::Null).unwrap())
}

/// `unserialize($serialized)`, a token.
fn unserialized(serialized: &Value) -> TokenRef {
    let Value::String(data) = serialized else {
        panic!("a serialized token");
    };
    let value = symfony_security_core::php::unserialize(
        data.as_bytes(),
        &php2rs_compatibility_tools::value::serialize::Classes::default(),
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
        class: STUB_USER_PROVIDER,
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
    let switch = (&*token as &dyn php2rs_compatibility_tools::value::PhpObject)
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
fn testTheKernelResponseListenerIsNotRegisteredOnTheDispatcher() {
    let token_storage = Arc::new(TokenStorage::new());
    let session = session();
    let request = request_with(&session, false);
    let dispatcher = Arc::new(EventDispatcher::new());
    let reader = token_storage.clone();
    let listener = ContextListener::new(
        token_storage.clone(),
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

    listener.authenticate(&mut request_event(&request)).unwrap();
    assert!(!dispatcher.has_listeners(None));

    token_storage
        .set_token(Some(password_token(
            user("test1", "pass1"),
            "phpunit",
            &["ROLE_USER"],
        )))
        .unwrap();

    listener
        .on_kernel_response(&response_event(&request))
        .unwrap();
    assert!(!dispatcher.has_listeners(None));
    assert_ne!(
        Value::Null,
        session.get("_security_session", Value::Null).unwrap()
    );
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
        class: STUB_USER_PROVIDER,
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
        class: STUB_USER_PROVIDER,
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
        php2rs_rustfony_security_http::firewall::context_listener::crc32c_hex(b"123456789"),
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

/// What a listener of `TokenDeauthenticatedEvent` reads.
struct Deauthenticated {
    reason: Option<String>,
    provider_classes: Vec<String>,
    exception: Option<Error>,
}

impl Deauthenticated {
    fn assert(&self, reason: &str, provider_classes: &[&str]) {
        assert_eq!(Some(reason), self.reason.as_deref());
        assert_eq!(provider_classes, self.provider_classes);
    }

    /// `assertSame($exception, $event->getException())` for a
    /// `DisabledException`.
    fn assert_disabled(&self, message: &str) {
        let exception = self.exception.as_ref().expect("an exception");
        assert!(matches!(exception.class, Class::Disabled));
        assert_eq!(message, exception.message);
    }
}

type CheckListener = Box<dyn Fn(&mut CheckRefreshedUserEvent) + Send + Sync>;

/// Refreshes `$token` from the session, with these listeners.
fn refresh_token(
    token: &TokenRef,
    providers: Vec<Arc<dyn UserProviderInterface>>,
    listeners: Vec<CheckListener>,
) -> (Arc<TokenStorage>, Option<Deauthenticated>) {
    let dispatcher = Arc::new(EventDispatcher::new());
    for listener in listeners {
        dispatcher
            .add_listener(
                CheckRefreshedUserEvent::CLASS,
                Listener::closure(move |event, _, _| {
                    listener(event.downcast_mut::<CheckRefreshedUserEvent>().unwrap());
                    Ok(())
                }),
                0,
            )
            .unwrap();
    }
    let deauthenticated = Arc::new(Mutex::new(None));
    let seen = deauthenticated.clone();
    dispatcher
        .add_listener(
            TokenDeauthenticatedEvent::CLASS,
            Listener::closure(move |event, _, _| {
                let event = event.downcast_mut::<TokenDeauthenticatedEvent>().unwrap();
                *seen.lock().unwrap() = Some(Deauthenticated {
                    reason: event.get_reason().map(str::to_owned),
                    provider_classes: event.get_provider_classes().to_vec(),
                    exception: event.get_exception().cloned(),
                });
                Ok(())
            }),
            0,
        )
        .unwrap();

    let token_storage = Arc::new(TokenStorage::new());
    let listener = ContextListener::new(
        token_storage.clone(),
        providers,
        "context_key",
        None,
        Some(dispatcher),
        None,
        None,
    )
    .unwrap();
    listener
        .authenticate(&mut request_event(&previous_session_request(token)))
        .unwrap();

    let deauthenticated = deauthenticated.lock().unwrap().take();
    (token_storage, deauthenticated)
}

fn foo_token() -> TokenRef {
    password_token(user("foo", "bar"), "context_key", &["ROLE_USER"])
}

fn dispatch_token_deauthenticated_event(
    providers: Vec<Arc<dyn UserProviderInterface>>,
) -> Deauthenticated {
    refresh_token(&foo_token(), providers, Vec::new())
        .1
        .expect("a TokenDeauthenticatedEvent")
}

/// `refreshUserWithListener()`: `$refreshedUser` is the user of the session
/// when absent.
fn refresh_user_with_listeners(
    listeners: Vec<CheckListener>,
    refreshed_user: Option<UserRef>,
    token: &TokenRef,
) -> (Arc<TokenStorage>, Option<Deauthenticated>) {
    let provider = Arc::new(TestProvider {
        class: STUB_USER_PROVIDER,
        supports: Box::new(|_| true),
        refresh: Box::new(move |user| {
            Ok(refreshed_user.clone().unwrap_or_else(|| Arc::clone(user)))
        }),
    });
    refresh_token(token, vec![provider], listeners)
}

fn refresh_user_with_listener(
    listener: impl Fn(&mut CheckRefreshedUserEvent) + Send + Sync + 'static,
    refreshed_user: Option<UserRef>,
) -> (Arc<TokenStorage>, Option<Deauthenticated>) {
    refresh_user_with_listeners(vec![Box::new(listener)], refreshed_user, &foo_token())
}

const USER_CHANGED: &str = "the user has changed";

#[test]
fn testDeauthenticatedEventCarriesTheReasonAndProviderWhenTheUserChanged() {
    dispatch_token_deauthenticated_event(vec![
        not_supporting(true),
        supporting(Some(user("foobar", "baz"))),
    ])
    .assert(USER_CHANGED, &[SUPPORTING_USER_PROVIDER]);
}

#[test]
fn testDeauthenticatedEventAggregatesEveryProviderThatSawAChange() {
    dispatch_token_deauthenticated_event(vec![
        supporting(Some(user("foobar", "baz"))),
        supporting(Some(user("foobar", "qux"))),
    ])
    .assert(
        USER_CHANGED,
        &[SUPPORTING_USER_PROVIDER, SUPPORTING_USER_PROVIDER],
    );
}

#[test]
fn testDeauthenticatedEventCarriesTheReasonAndProvidersWhenTheUserWasNotFound() {
    dispatch_token_deauthenticated_event(vec![supporting(None), supporting(None)]).assert(
        "the user could not be found by any user provider",
        &[SUPPORTING_USER_PROVIDER, SUPPORTING_USER_PROVIDER],
    );
}

/// Only the provider that detected the change is reported, not the one that
/// did not find the user.
#[test]
fn testUserChangedTakesPrecedenceOverUserNotFoundInTheDeauthenticatedEvent() {
    dispatch_token_deauthenticated_event(vec![
        supporting(None),
        supporting(Some(user("foobar", "baz"))),
    ])
    .assert(USER_CHANGED, &[SUPPORTING_USER_PROVIDER]);
}

#[test]
fn testTokenIsDeauthenticatedWhenAListenerReportsTheUserAsChanged() {
    let (token_storage, _) =
        refresh_user_with_listener(|event| event.set_user_changed(true, None), None);

    assert!(token_storage.get_token().unwrap().is_none());
}

const DISABLED_MESSAGE: &str = "User account is disabled.";

#[expect(
    clippy::unnecessary_wraps,
    reason = "the event takes an optional exception"
)]
fn disabled(message: &str) -> Option<Error> {
    Some(Error::new(Class::Disabled, message))
}

#[test]
fn testTheDeauthenticatedEventCarriesTheExceptionAListenerGave() {
    let (_, deauthenticated) = refresh_user_with_listener(
        |event| event.set_user_changed(true, disabled(DISABLED_MESSAGE)),
        None,
    );

    let deauthenticated = deauthenticated.unwrap();
    deauthenticated.assert_disabled(DISABLED_MESSAGE);
    assert_eq!(Some(DISABLED_MESSAGE), deauthenticated.reason.as_deref());
}

#[test]
fn testTheDeauthenticationReasonFallsBackToTheMessageKeyOfTheException() {
    let (_, deauthenticated) =
        refresh_user_with_listener(|event| event.set_user_changed(true, disabled("")), None);

    assert_eq!(
        Some("Account is disabled."),
        deauthenticated.unwrap().reason.as_deref()
    );
}

#[test]
fn testAListenerCanKeepATokenTheBuiltInChecksReportedAsChanged() {
    let (token_storage, _) = refresh_user_with_listener(
        |event| event.set_user_changed(false, None),
        Some(user("foo", "baz")),
    );

    let token = token_storage.get_token().unwrap().unwrap();
    assert_eq!("foo", token.get_user_identifier());
}

#[test]
fn testALaterListenerConfirmingTheChangeKeepsTheExceptionAnEarlierOneGave() {
    let (_, deauthenticated) = refresh_user_with_listeners(
        vec![
            Box::new(|event| event.set_user_changed(true, disabled(DISABLED_MESSAGE))),
            Box::new(|event| event.set_user_changed(true, None)),
        ],
        None,
        &foo_token(),
    );

    deauthenticated.unwrap().assert_disabled(DISABLED_MESSAGE);
}

/// `refreshUser()` recurses into the original token, so the impersonator is
/// seen first.
#[test]
fn testTheEventIsDispatchedForBothUsersOfASwitchUserToken() {
    let impersonator_roles = ["ROLE_ADMIN", "ROLE_ALLOWED_TO_SWITCH"];
    let original_token = password_token(
        in_memory("admin", "pass", &impersonator_roles),
        "context_key",
        &impersonator_roles,
    );
    let token = switch_user_token(
        in_memory("user", "pass", &["ROLE_USER"]),
        &["ROLE_USER"],
        original_token,
    );
    let refreshed_users = Arc::new(Mutex::new(Vec::new()));
    let seen = refreshed_users.clone();

    let (token_storage, _) = refresh_user_with_listeners(
        vec![Box::new(move |event| {
            let user = event.get_refreshed_user().get_user_identifier();
            seen.lock().unwrap().push(user);
        })],
        None,
        &token,
    );

    assert_eq!(vec!["admin", "user"], *refreshed_users.lock().unwrap());
    assert!(is_instance_of(
        &*token_storage.get_token().unwrap().unwrap(),
        "Symfony\\Component\\Security\\Core\\Authentication\\Token\\SwitchUserToken"
    ));
}

#[test]
fn testTheEventIsSeededWithTheVerdictOfTheBuiltInChecks() {
    let verdicts = Arc::new(Mutex::new(Vec::new()));
    let collect = || {
        let seen = verdicts.clone();
        move |event: &mut CheckRefreshedUserEvent| {
            seen.lock().unwrap().push(event.is_user_changed());
        }
    };

    refresh_user_with_listener(collect(), None);
    refresh_user_with_listener(collect(), Some(user("foo", "baz")));

    assert_eq!(vec![false, true], *verdicts.lock().unwrap());
}

#[test]
fn testTheEventCarriesTheTokenAndBothUsers() {
    let refreshed_user = user("foo", "bar");
    let checked = Arc::new(Mutex::new(None));
    let seen = checked.clone();

    refresh_user_with_listener(
        move |event| {
            *seen.lock().unwrap() = Some((
                event.get_token().clone(),
                event.get_original_user().clone(),
                event.get_refreshed_user().clone(),
            ));
        },
        Some(refreshed_user.clone()),
    );

    let (token, original, refreshed) = checked.lock().unwrap().take().unwrap();
    assert!(is_instance_of(
        &*token,
        "Symfony\\Component\\Security\\Core\\Authentication\\Token\\UsernamePasswordToken"
    ));
    assert_eq!("foo", original.get_user_identifier());
    assert!(Arc::ptr_eq(&refreshed_user, &refreshed));
}

/// The variable with the token of the session, two hexadecimal digits for
/// each byte.
const SESSION_TOKEN: &str = "SYMFONY_TEST_SESSION_TOKEN";

/// The child: run by the next test only.
#[test]
#[ignore = "run by a test of this module in a new process"]
fn childReadsTheToken() {
    let digits = std::env::var(SESSION_TOKEN).unwrap();
    let pairs = (0..digits.len()).step_by(2);
    let token: Vec<u8> = pairs
        .map(|at| u8::from_str_radix(&digits[at..at + 2], 16).unwrap())
        .collect();
    let session = session();
    let token = Value::String(token.into());
    session.set("_security_context_key", token).unwrap();
    let request = request_with(&session, true);

    let storage = authenticate(vec![supporting(Some(user("user", "pass")))], &request);

    assert!(storage.get_token().unwrap().is_some());
}

/// A server that starts again keeps its users, as PHP does.
#[test]
fn new_process_reads_the_token_of_an_authenticator() {
    let token = PostAuthenticationToken::new(user("user", "pass"), "context_key", Vec::new());
    let Value::String(token) = serialized(&token.unwrap().into_ref()) else {
        panic!("a serialized token is a string");
    };
    let bytes = token.as_bytes().iter();
    let digits: Vec<String> = bytes.map(|byte| format!("{byte:02x}")).collect();

    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "context_listener_test::childReadsTheToken",
            "--exact",
            "--ignored",
        ])
        .env(SESSION_TOKEN, digits.concat())
        .output()
        .unwrap();

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
}

/// `class StrictModeMockArraySessionStorage extends MockArraySessionStorage`:
/// starts a session destroyed by another request under a new id, as PHP does
/// in strict mode.
#[derive(Debug, Default)]
struct StrictModeMockArraySessionStorage {
    parent: MockArraySessionStorage,
    destroyed: AtomicBool,
}

type SessionResult<T> = symfony_http_foundation::exception::Result<T>;

impl StrictModeMockArraySessionStorage {
    fn destroy(&self) {
        self.destroyed.store(true, Ordering::SeqCst);
    }
}

impl SessionStorageInterface for StrictModeMockArraySessionStorage {
    fn start(&self) -> SessionResult<bool> {
        if !self.parent.is_started() && self.destroyed.swap(false, Ordering::SeqCst) {
            let id = php2rs_compatibility_tools::value::random::random_bytes(16).unwrap();
            let id = php2rs_compatibility_tools::value::url::bin2hex(&id);
            self.parent.set_id(&String::from_utf8(id).unwrap())?;
            self.parent.set_session_data(&PhpArray::new());
        }
        self.parent.start()
    }

    fn is_started(&self) -> bool {
        self.parent.is_started()
    }

    fn get_id(&self) -> String {
        self.parent.get_id()
    }

    fn set_id(&self, id: &str) -> SessionResult<()> {
        self.parent.set_id(id)
    }

    fn get_name(&self) -> String {
        self.parent.get_name()
    }

    fn set_name(&self, name: &str) -> SessionResult<()> {
        self.parent.set_name(name)
    }

    fn regenerate(&self, destroy: bool, lifetime: Option<i64>) -> SessionResult<bool> {
        self.start()?;
        self.parent.regenerate(destroy, lifetime)
    }

    fn save(&self) -> SessionResult<()> {
        self.parent.save()
    }

    fn clear(&self) -> SessionResult<()> {
        self.parent.clear()
    }

    fn get_bag(&self, name: &str) -> SessionResult<Arc<dyn SessionBagInterface>> {
        self.start()?;
        self.parent.get_bag(name)
    }

    fn register_bag(&self, bag: Arc<dyn SessionBagInterface>) -> SessionResult<()> {
        self.parent.register_bag(bag)
    }

    fn get_metadata_bag(&self) -> Arc<MetadataBag> {
        self.parent.get_metadata_bag()
    }
}

const SESSION_KEY: &str = "_security_context_key";

/// What `authenticateFromSession()` returns, with the session and its
/// storage.
struct FromSession {
    storage: Arc<StrictModeMockArraySessionStorage>,
    session: Arc<Session>,
    request: RequestHandle,
    token_storage: Arc<TokenStorage>,
    listener: Arc<ContextListener>,
}

impl FromSession {
    /// A request with this session cookie, if any, and its listener, which
    /// has authenticated it.
    fn authenticate(
        storage: Arc<StrictModeMockArraySessionStorage>,
        session: Arc<Session>,
        cookie: Option<&str>,
        providers: Vec<Arc<dyn UserProviderInterface>>,
        session_tracker_enabler: Option<SessionTrackerEnabler>,
    ) -> Self {
        let request = request_with(&session, false);
        if let Some(cookie) = cookie {
            request.with_mut(|r| {
                r.cookies_mut()
                    .set("MOCKSESSID", Value::from(cookie))
                    .unwrap();
            });
        }

        let token_storage = Arc::new(TokenStorage::new());
        let listener = ContextListener::new(
            token_storage.clone(),
            providers,
            "context_key",
            None,
            None,
            None,
            session_tracker_enabler,
        )
        .unwrap();
        listener.authenticate(&mut request_event(&request)).unwrap();

        Self {
            storage,
            session,
            request,
            token_storage,
            listener,
        }
    }

    /// `authenticateFromSession($storage, $token, $users)`.
    fn with(token: &TokenRef, users: &PhpArray) -> Self {
        let storage = Arc::new(StrictModeMockArraySessionStorage::default());
        let session = Arc::new(Session::new(storage.clone(), None, None, None).unwrap());
        session.set(SESSION_KEY, serialized(token)).unwrap();
        session.save().unwrap();

        let id = session.get_id();
        Self::authenticate(
            storage,
            session,
            Some(&id),
            vec![Arc::new(InMemoryUserProvider::new(users).unwrap())],
            Some(Arc::new(|| {})),
        )
    }

    fn new() -> Self {
        Self::with(&foo_token(), &users())
    }

    fn on_kernel_response(&self) {
        self.listener
            .on_kernel_response(&response_event(&self.request))
            .unwrap();
    }

    fn token(&self) -> TokenRef {
        self.token_storage.get_token().unwrap().unwrap()
    }

    fn set_token(&self, token: TokenRef) {
        self.token_storage.set_token(Some(token)).unwrap();
    }

    /// `unserialize($session->get('_security_context_key'))`.
    fn stored(&self) -> TokenRef {
        unserialized(&self.session.get(SESSION_KEY, Value::Null).unwrap())
    }

    fn has_stored(&self) -> bool {
        self.session.has(SESSION_KEY).unwrap()
    }
}

/// The default users of `authenticateFromSession()`.
fn users() -> PhpArray {
    php_array![
        "foo" => php_array!["password" => "bar"],
        "admin" => php_array!["password" => "bar"],
    ]
}

fn bar_token() -> TokenRef {
    password_token(in_memory("bar", "bar", &[]), "context_key", &["ROLE_USER"])
}

#[test]
fn testTokenIsNotStoredInANewSessionWhenTheSessionWasDestroyedAfterBeingSaved() {
    let test = FromSession::new();
    let session_id = test.session.get_id();

    test.session.save().unwrap();
    test.storage.destroy();
    test.on_kernel_response();

    assert_ne!(session_id, test.session.get_id());
    assert_eq!(PhpArray::new(), test.session.all().unwrap());
}

#[test]
fn testTokenIsNotStoredWhenTheSessionWasDestroyedAndStartedAgainDuringTheRequest() {
    let test = FromSession::new();

    test.session.save().unwrap();
    test.storage.destroy();
    test.session.set("foo", Value::from("bar")).unwrap();
    test.on_kernel_response();

    assert_eq!(php_array!["foo" => "bar"], test.session.all().unwrap());
}

#[test]
fn testTokenIsStoredWhenTheSessionWasSavedDuringTheRequest() {
    let test = FromSession::new();
    let session_id = test.session.get_id();

    test.session.save().unwrap();
    test.token()
        .set_attribute("foo", Value::from("bar"))
        .unwrap();
    let usage_index = usage(&test.session);
    test.on_kernel_response();

    assert_eq!(session_id, test.session.get_id());
    assert_eq!(usage_index, usage(&test.session));
    assert_eq!(
        Value::from("bar"),
        test.stored().get_attribute("foo").unwrap()
    );
}

#[test]
fn testTokenIsStoredWhenTheSessionWasMigratedDuringTheRequest() {
    let test = FromSession::new();
    let session_id = test.session.get_id();

    test.session.migrate(true, None).unwrap();
    test.session.save().unwrap();
    test.token()
        .set_attribute("foo", Value::from("bar"))
        .unwrap();
    test.on_kernel_response();

    assert_ne!(session_id, test.session.get_id());
    assert_eq!(
        Value::from("bar"),
        test.stored().get_attribute("foo").unwrap()
    );
}

#[test]
fn testTokenIsStoredWhenTheSessionWasClearedDuringTheRequest() {
    let test = FromSession::new();

    test.session.clear().unwrap();
    test.on_kernel_response();

    assert_eq!("foo", test.stored().get_user_identifier());
}

const USERNAME_PASSWORD_TOKEN: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\UsernamePasswordToken";
const SWITCH_USER_TOKEN: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\SwitchUserToken";
const REMEMBER_ME_TOKEN: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\RememberMeToken";

#[rstest]
#[case::login_that_migrates_the_session(
    |test: &FromSession| {
        test.session.migrate(true, None).unwrap();
        test.set_token(bar_token());
    },
    USERNAME_PASSWORD_TOKEN,
    "bar"
)]
#[case::login_that_invalidates_the_session(
    |test: &FromSession| {
        test.session.invalidate(None).unwrap();
        test.set_token(bar_token());
    },
    USERNAME_PASSWORD_TOKEN,
    "bar"
)]
#[case::impersonation(
    |test: &FromSession| {
        let user = in_memory("bar", "bar", &[]);
        test.set_token(switch_user_token(user, &["ROLE_USER"], test.token()));
    },
    SWITCH_USER_TOKEN,
    "bar"
)]
#[case::exit_of_impersonation(
    |test: &FromSession| {
        let token = test.token();
        let switch = (&*token as &dyn PhpObject)
            .downcast_ref::<SwitchUserToken>()
            .unwrap();
        test.set_token(Arc::clone(switch.get_original_token()));
    },
    USERNAME_PASSWORD_TOKEN,
    "admin"
)]
fn testTokenSetDuringTheRequestIsStored(
    #[case] change_token: fn(&FromSession),
    #[case] expected_class: &str,
    #[case] expected_user_identifier: &str,
) {
    let original = password_token(
        in_memory("admin", "bar", &[]),
        "context_key",
        &["ROLE_ADMIN"],
    );
    let token = switch_user_token(in_memory("foo", "bar", &[]), &["ROLE_USER"], original);
    let test = FromSession::with(&token, &users());

    change_token(&test);
    test.on_kernel_response();

    let token = test.stored();
    assert_eq!(expected_class, token.class());
    assert_eq!(expected_user_identifier, token.get_user_identifier());
}

#[test]
fn testTokenSetDuringTheRequestIsStoredInTheNewSessionOfAnExpiredSessionCookie() {
    let storage = Arc::new(StrictModeMockArraySessionStorage::default());
    storage.set_id("expired").unwrap();
    storage.destroy();
    let session = Arc::new(Session::new(storage.clone(), None, None, None).unwrap());
    let test = FromSession::authenticate(storage, session, Some("expired"), Vec::new(), None);
    assert!(test.token_storage.get_token().unwrap().is_none());
    let session_id = test.session.get_id();

    let token = RememberMeToken::new(in_memory("foo", "bar", &[]), "context_key").unwrap();
    test.set_token(token.into_ref());
    test.session.save().unwrap();
    test.storage.destroy();
    test.on_kernel_response();

    assert_ne!(session_id, test.session.get_id());
    assert_eq!(REMEMBER_ME_TOKEN, test.stored().class());
}

#[test]
fn testTokenSetDuringTheRequestIsStoredWithoutSessionCookie() {
    let storage = Arc::new(StrictModeMockArraySessionStorage::default());
    let session = Arc::new(Session::new(storage.clone(), None, None, None).unwrap());
    let test = FromSession::authenticate(storage, session, None, Vec::new(), None);

    test.set_token(foo_token());
    test.on_kernel_response();

    assert_eq!("foo", test.stored().get_user_identifier());
}

#[test]
fn testTokenIsRemovedOnLogout() {
    let test = FromSession::new();

    test.token_storage.set_token(None).unwrap();
    test.session.invalidate(None).unwrap();
    test.on_kernel_response();

    assert!(!test.has_stored());
}

#[test]
fn testTokenIsRemovedWhenTheUserChanged() {
    let users = php_array!["foo" => php_array!["password" => "changed"]];
    let test = FromSession::with(&foo_token(), &users);
    assert!(test.token_storage.get_token().unwrap().is_none());

    test.session.save().unwrap();
    test.on_kernel_response();

    assert!(!test.has_stored());
}
