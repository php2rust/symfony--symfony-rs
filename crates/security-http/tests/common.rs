//! Helpers shared by the tests.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, Value};
use php2rs_rustfony_security_http::authenticator::debug::UnsupportedReasons;
use php2rs_rustfony_security_http::security_request_attributes::SecurityRequestAttributes;
use psr_log::{Context, LogLevel, LoggerInterface};
use symfony_http_foundation::request::{Create, Parameters, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelRef};
use symfony_security_core::Error;
use symfony_security_core::authorization::{AccessDecision, AuthorizationCheckerInterface};
use symfony_security_csrf::{CsrfToken, CsrfTokenManagerInterface, Error as CsrfError};

/// `$this->createStub(HttpKernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

pub fn kernel() -> KernelRef {
    Arc::new(StubKernel)
}

/// `new Request()`.
pub fn request() -> RequestHandle {
    Handle::new(Request::new(Parameters::default()).unwrap())
}

/// `new Request([], [], [], [], [], ['REQUEST_METHOD' => $method])`.
pub fn request_with_method(method: &str) -> RequestHandle {
    let mut parameters = Parameters::default();
    parameters
        .server
        .insert("REQUEST_METHOD", Value::from(method));
    Handle::new(Request::new(parameters).unwrap())
}

/// `createMock(AuthorizationCheckerInterface::class)`: answers `granted`
/// and records each `isGranted($attribute, $subject)` call.
#[derive(Default)]
pub struct MockAuthorizationChecker {
    pub granted: bool,
    pub calls: Mutex<Vec<(Value, Value)>>,
}

impl MockAuthorizationChecker {
    pub fn returning(granted: bool) -> Arc<Self> {
        Arc::new(Self {
            granted,
            calls: Mutex::default(),
        })
    }

    pub fn calls(&self) -> Vec<(Value, Value)> {
        self.calls.lock().unwrap().clone()
    }
}

impl AuthorizationCheckerInterface for MockAuthorizationChecker {
    fn is_granted(
        &self,
        attribute: &Value,
        subject: &Value,
        _access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        self.calls
            .lock()
            .unwrap()
            .push((attribute.clone(), subject.clone()));
        Ok(self.granted)
    }
}

/// The security-core error a throwable is.
pub fn security_error(e: &Throwable) -> &Error {
    e.downcast_ref::<Error>().expect("a security-core error")
}

/// `$this->createStub(AuthenticationSuccessHandlerInterface::class)`.
pub struct StubSuccessHandler;

impl php2rs_rustfony_security_http::authentication::AuthenticationSuccessHandlerInterface
    for StubSuccessHandler
{
    fn on_authentication_success(
        &self,
        _: &RequestHandle,
        _: &symfony_security_core::authentication::token::TokenRef,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        Ok(None)
    }
}

/// `$this->createStub(AuthenticationFailureHandlerInterface::class)`.
pub struct StubFailureHandler;

impl php2rs_rustfony_security_http::authentication::AuthenticationFailureHandlerInterface
    for StubFailureHandler
{
    fn on_authentication_failure(
        &self,
        _: &RequestHandle,
        _: &Error,
    ) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

/// `new Session(new MockArraySessionStorage())`.
pub fn mock_session()
-> Arc<dyn symfony_http_foundation::session::session_interface::SessionInterface> {
    use symfony_http_foundation::session::Session;
    use symfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;
    let storage = Arc::new(MockArraySessionStorage::new("MOCKSESSID", None));
    Arc::new(Session::new(storage, None, None, None).unwrap())
}

/// `new Session(new NativeSessionStorage())`.
pub fn native_session()
-> Arc<dyn symfony_http_foundation::session::session_interface::SessionInterface> {
    use symfony_http_foundation::session::Session;
    use symfony_http_foundation::session::storage::native_session_storage::NativeSessionStorage;
    let storage = NativeSessionStorage::new(
        &php2rs_compatibility_tools::value::PhpArray::new(),
        None,
        None,
    )
    .unwrap();
    Arc::new(Session::new(Arc::new(storage), None, None, None).unwrap())
}

/// `Request::create($uri, 'POST', $parameters)` with a mock session.
pub fn post_request(
    uri: &str,
    parameters: php2rs_compatibility_tools::value::PhpArray,
) -> RequestHandle {
    let mut request = Request::create_with(
        uri,
        symfony_http_foundation::request::Create {
            method: Some("POST".into()),
            parameters,
            ..Default::default()
        },
    )
    .unwrap();
    request.set_session(mock_session());
    Handle::new(request)
}

/// `$this->createMock(SessionInterface::class)`: a mock session that
/// records `migrate()` and `invalidate()` calls; the other methods work
/// on a mock array session.
#[derive(Debug)]
pub struct RecordingSession {
    inner: Arc<dyn symfony_http_foundation::session::session_interface::SessionInterface>,
    /// `migrate($destroy)` calls.
    pub migrations: Mutex<Vec<bool>>,
    /// `invalidate()` calls.
    pub invalidations: Mutex<usize>,
    /// `get($name)`, `set($name, $value)` and `remove($name)` calls:
    /// method, name and the value set (null for the others).
    pub calls: Mutex<Vec<(&'static str, String, Value)>>,
}

impl RecordingSession {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: mock_session(),
            migrations: Mutex::default(),
            invalidations: Mutex::default(),
            calls: Mutex::default(),
        })
    }
}

impl symfony_http_foundation::session::session_interface::SessionInterface for RecordingSession {
    fn start(&self) -> symfony_http_foundation::exception::Result<bool> {
        self.inner.start()
    }

    fn get_id(&self) -> String {
        self.inner.get_id()
    }

    fn set_id(&self, id: &str) -> symfony_http_foundation::exception::Result<()> {
        self.inner.set_id(id)
    }

    fn get_name(&self) -> String {
        self.inner.get_name()
    }

    fn set_name(&self, name: &str) -> symfony_http_foundation::exception::Result<()> {
        self.inner.set_name(name)
    }

    fn invalidate(
        &self,
        _lifetime: Option<i64>,
    ) -> symfony_http_foundation::exception::Result<bool> {
        *self.invalidations.lock().unwrap() += 1;
        Ok(true)
    }

    fn migrate(
        &self,
        destroy: bool,
        _lifetime: Option<i64>,
    ) -> symfony_http_foundation::exception::Result<bool> {
        self.migrations.lock().unwrap().push(destroy);
        Ok(true)
    }

    fn save(&self) -> symfony_http_foundation::exception::Result<()> {
        self.inner.save()
    }

    fn has(&self, name: &str) -> symfony_http_foundation::exception::Result<bool> {
        self.inner.has(name)
    }

    fn get(&self, name: &str, default: Value) -> symfony_http_foundation::exception::Result<Value> {
        self.calls
            .lock()
            .unwrap()
            .push(("get", name.to_owned(), Value::Null));
        self.inner.get(name, default)
    }

    fn set(&self, name: &str, value: Value) -> symfony_http_foundation::exception::Result<()> {
        self.calls
            .lock()
            .unwrap()
            .push(("set", name.to_owned(), value.clone()));
        self.inner.set(name, value)
    }

    fn all(
        &self,
    ) -> symfony_http_foundation::exception::Result<php2rs_compatibility_tools::value::PhpArray>
    {
        self.inner.all()
    }

    fn replace(
        &self,
        attributes: &php2rs_compatibility_tools::value::PhpArray,
    ) -> symfony_http_foundation::exception::Result<()> {
        self.inner.replace(attributes)
    }

    fn remove(&self, name: &str) -> symfony_http_foundation::exception::Result<Value> {
        self.calls
            .lock()
            .unwrap()
            .push(("remove", name.to_owned(), Value::Null));
        self.inner.remove(name)
    }

    fn clear(&self) -> symfony_http_foundation::exception::Result<()> {
        self.inner.clear()
    }

    fn is_started(&self) -> bool {
        self.inner.is_started()
    }

    fn register_bag(
        &self,
        bag: Arc<dyn symfony_http_foundation::session::session_bag_interface::SessionBagInterface>,
    ) -> symfony_http_foundation::exception::Result<()> {
        self.inner.register_bag(bag)
    }

    fn get_bag(
        &self,
        name: &str,
    ) -> symfony_http_foundation::exception::Result<
        Arc<dyn symfony_http_foundation::session::session_bag_interface::SessionBagInterface>,
    > {
        self.inner.get_bag(name)
    }

    fn get_metadata_bag(
        &self,
    ) -> Arc<symfony_http_foundation::session::storage::metadata_bag::MetadataBag> {
        self.inner.get_metadata_bag()
    }
}

/// `new Request()` with the session.
pub fn request_with_session(
    session: Arc<dyn symfony_http_foundation::session::session_interface::SessionInterface>,
) -> RequestHandle {
    let request = request();
    request.with_mut(|r| r.set_session(session));
    request
}

/// `$this->createMock(CsrfTokenManagerInterface::class)`: `isTokenValid()`
/// answers `valid` and records its token.
#[derive(Debug)]
pub struct MockCsrfTokenManager {
    valid: bool,
    pub checked: Mutex<Vec<CsrfToken>>,
}

impl MockCsrfTokenManager {
    pub fn returning(valid: bool) -> Arc<Self> {
        Arc::new(Self {
            valid,
            checked: Mutex::default(),
        })
    }
}

impl CsrfTokenManagerInterface for MockCsrfTokenManager {
    fn get_token(&self, token_id: &str) -> Result<CsrfToken, CsrfError> {
        Ok(CsrfToken::new(token_id, None))
    }

    fn refresh_token(&self, token_id: &str) -> Result<CsrfToken, CsrfError> {
        Ok(CsrfToken::new(token_id, None))
    }

    fn remove_token(&self, _token_id: &str) -> Result<Option<String>, CsrfError> {
        Ok(None)
    }

    fn is_token_valid(&self, token: &CsrfToken) -> Result<bool, CsrfError> {
        self.checked.lock().unwrap().push(token.clone());
        Ok(self.valid)
    }
}

/// `$request->attributes->get(ResponseListener::COOKIE_ATTR_NAME)`: the
/// remember-me cookie a handler created.
pub fn remember_me_cookie(
    request: &RequestHandle,
) -> Option<symfony_http_foundation::cookie::Cookie> {
    request.with(|r| {
        let name = php2rs_rustfony_security_http::remember_me::response_listener::COOKIE_ATTR_NAME;
        r.attributes().has(name).then(|| {
            symfony_http_foundation::cookie_object::CookieObject::cookie(
                &r.attributes().get(name, Value::Null),
            )
            .expect("a cookie")
        })
    })
}

/// `$this->createMock(RememberMeHandlerInterface::class)`: records the
/// calls; `consumeRememberMeCookie()` gives a new user.
#[derive(Default)]
pub struct MockRememberMeHandler {
    /// The users of `createRememberMeCookie()`.
    pub created: Mutex<Vec<String>>,
    /// The details of `consumeRememberMeCookie()`.
    pub consumed: Mutex<Vec<php2rs_rustfony_security_http::remember_me::RememberMeDetails>>,
    /// `clearRememberMeCookie()` calls.
    pub cleared: Mutex<usize>,
}

impl php2rs_rustfony_security_http::remember_me::RememberMeHandlerInterface
    for MockRememberMeHandler
{
    fn create_remember_me_cookie(
        &self,
        user: &symfony_security_core::user::UserRef,
    ) -> Result<(), Error> {
        self.created
            .lock()
            .unwrap()
            .push(user.get_user_identifier());
        Ok(())
    }

    fn consume_remember_me_cookie(
        &self,
        remember_me_details: &php2rs_rustfony_security_http::remember_me::RememberMeDetails,
    ) -> Result<symfony_security_core::user::UserRef, Error> {
        self.consumed
            .lock()
            .unwrap()
            .push(remember_me_details.clone());
        Ok(Arc::new(symfony_security_core::user::InMemoryUser::new(
            Some(remember_me_details.get_user_identifier()),
            None,
            Vec::new(),
            true,
        )?))
    }

    fn clear_remember_me_cookie(&self) -> Result<(), Error> {
        *self.cleared.lock().unwrap() += 1;
        Ok(())
    }
}

/// `$request->attributes->set(SecurityRequestAttributes::UNSUPPORTED_REASONS,
/// $reasons = new UnsupportedReasons())`.
pub fn collect_unsupported_reasons(request: &RequestHandle) -> Arc<UnsupportedReasons> {
    let reasons = Arc::new(UnsupportedReasons::default());
    request.with_mut(|r| {
        r.attributes_mut().set(
            SecurityRequestAttributes::UNSUPPORTED_REASONS,
            reasons.value(),
        );
    });
    reasons
}

/// `Request::create($uri, $method, server: $server)`.
pub fn create_request(
    uri: &str,
    method: &str,
    server: php2rs_compatibility_tools::value::PhpArray,
) -> RequestHandle {
    Handle::new(
        Request::create_with(
            uri,
            Create {
                method: Some(method.into()),
                server,
                ..Create::default()
            },
        )
        .unwrap(),
    )
}

/// A logger that keeps its records.
#[derive(Default)]
pub struct RecordingLogger {
    pub records: Mutex<Vec<(LogLevel, String, Context)>>,
}

impl RecordingLogger {
    /// The messages of a level.
    pub fn messages(&self, level: LogLevel) -> Vec<String> {
        self.records
            .lock()
            .unwrap()
            .iter()
            .filter(|(l, ..)| *l == level)
            .map(|(_, message, _)| message.clone())
            .collect()
    }
}

impl LoggerInterface for RecordingLogger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        self.records
            .lock()
            .unwrap()
            .push((level, message.to_owned(), context));
    }
}

/// `new HttpUtils()`.
pub fn http_utils() -> Arc<php2rs_rustfony_security_http::http_utils::HttpUtils> {
    Arc::new(php2rs_rustfony_security_http::http_utils::HttpUtils::new(
        None, None, None, None,
    ))
}

/// `$response->headers->get($name)`.
pub fn response_header(response: &Response, name: &str) -> Option<String> {
    response
        .headers()
        .get(name, None)
        .map(|value| value.to_string_lossy().into_owned())
}

/// `$passport->getBadge(AuthenticationMethodBadge::class)->methods`.
pub fn authentication_methods(
    passport: &php2rs_rustfony_security_http::authenticator::passport::Passport,
) -> Vec<String> {
    use php2rs_rustfony_security_http::authenticator::passport::badge::{
        AuthenticationMethodBadge, authentication_method_badge,
    };
    passport
        .badge::<AuthenticationMethodBadge>(authentication_method_badge::CLASS)
        .unwrap()
        .methods
        .clone()
}

/// `$this->createMock(PasswordHasherInterface::class)`: records what it
/// hashes and what it verifies.
#[derive(Default)]
pub struct RecordingHasher {
    pub hashed: Mutex<Vec<String>>,
    pub verified: Mutex<Vec<String>>,
}

impl RecordingHasher {
    pub fn hashed(&self) -> Vec<String> {
        self.hashed.lock().unwrap().clone()
    }

    pub fn verified(&self) -> Vec<String> {
        self.verified.lock().unwrap().clone()
    }

    /// `new PasswordHasherFactory([InMemoryUser::class => $hasher])`.
    pub fn factory(
        self: &Arc<Self>,
    ) -> Arc<dyn symfony_password_hasher::PasswordHasherFactoryInterface> {
        Arc::new(symfony_password_hasher::PasswordHasherFactory::new([(
            symfony_security_core::user::in_memory_user::IN_MEMORY_USER,
            symfony_password_hasher::HasherConfig::Hasher(self.clone()),
        )]))
    }
}

impl symfony_password_hasher::PasswordHasherInterface for RecordingHasher {
    fn hash(
        &self,
        plain_password: &str,
        _salt: Option<&str>,
    ) -> Result<String, symfony_password_hasher::Error> {
        self.hashed.lock().unwrap().push(plain_password.to_owned());
        Ok("password-hash".to_owned())
    }

    fn verify(
        &self,
        _hashed_password: &str,
        plain_password: &str,
        _salt: Option<&str>,
    ) -> Result<bool, symfony_password_hasher::Error> {
        self.verified
            .lock()
            .unwrap()
            .push(plain_password.to_owned());
        Ok(false)
    }

    fn needs_rehash(&self, _hashed_password: &str) -> bool {
        false
    }

    fn class_name(&self) -> &'static str {
        "MockObject_PasswordHasherInterface"
    }
}

/// `new PasswordHasherFactory([InMemoryUser::class => ['algorithm' =>
/// 'plaintext']])`.
pub fn plaintext_hasher_factory() -> Arc<dyn symfony_password_hasher::PasswordHasherFactoryInterface>
{
    Arc::new(symfony_password_hasher::PasswordHasherFactory::new([(
        symfony_security_core::user::in_memory_user::IN_MEMORY_USER,
        symfony_password_hasher::HasherConfig::options(
            php2rs_compatibility_tools::value::php_array!["algorithm" => "plaintext"],
        ),
    )]))
}

/// `new PasswordHasherFactory([])`.
pub fn empty_hasher_factory() -> Arc<dyn symfony_password_hasher::PasswordHasherFactoryInterface> {
    let none: [(&str, symfony_password_hasher::HasherConfig); 0] = [];
    Arc::new(symfony_password_hasher::PasswordHasherFactory::new(none))
}

/// `LdapBadge::class`.
pub const LDAP_BADGE: &str = "Symfony\\Component\\Ldap\\Security\\LdapBadge";

/// `$this->createStub(BadgeInterface::class)`.
#[derive(Debug)]
pub struct StubBadge;

impl php2rs_rustfony_security_http::authenticator::passport::badge::BadgeInterface for StubBadge {
    fn class(&self) -> &'static str {
        "TestStub_BadgeInterface"
    }

    fn is_resolved(&self) -> bool {
        false
    }
}

/// `new ResponseEvent($kernel, $request,
/// HttpKernelInterface::MAIN_REQUEST, $response)`.
pub fn response_event(
    request: &RequestHandle,
    response: &ResponseHandle,
) -> symfony_http_kernel::event::ResponseEvent {
    symfony_http_kernel::event::ResponseEvent::new(
        kernel(),
        request.clone(),
        <dyn HttpKernelInterface>::MAIN_REQUEST,
        response.clone(),
        None,
    )
}

/// What `f` gives, and the messages of the deprecations it triggers.
pub fn collect_deprecations<R>(f: impl FnOnce() -> R) -> (R, Vec<String>) {
    let (result, deprecations) = symfony_deprecation_contracts::collect(f);
    let messages = deprecations
        .iter()
        .map(|deprecation| String::from_utf8_lossy(&deprecation.message).into_owned())
        .collect();
    (result, messages)
}
