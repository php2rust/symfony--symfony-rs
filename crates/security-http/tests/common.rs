//! Helpers shared by the tests.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php_value::{Handle, Value};
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelRef};
use symfony_security_core::Error;
use symfony_security_core::authorization::{AccessDecision, AuthorizationCheckerInterface};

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

impl symfony_security_http::authentication::AuthenticationSuccessHandlerInterface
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

impl symfony_security_http::authentication::AuthenticationFailureHandlerInterface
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

/// `Request::create($uri, 'POST', $parameters)` with a mock session.
pub fn post_request(uri: &str, parameters: php_value::PhpArray) -> RequestHandle {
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
