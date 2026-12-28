//! `createMock()`/`createStub()` of `TokenGeneratorInterface`,
//! `TokenStorageInterface`, `LoggerInterface`, `Session` and
//! `HttpKernelInterface`: answers set by the test (a stub's defaults
//! otherwise: `false`, `''`, `null`) and the calls they received.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value};
use php2rs_rustfony_security_csrf::Error;
use php2rs_rustfony_security_csrf::token_generator::TokenGeneratorInterface;
use php2rs_rustfony_security_csrf::token_storage::TokenStorageInterface;
use psr_log::{Context, LogLevel, LoggerInterface};
use symfony_http_foundation::exception::{Class, Error as HttpError, Result as HttpResult};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::session::session_bag_interface::SessionBagInterface;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_foundation::session::storage::metadata_bag::MetadataBag;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::HttpKernelInterface;

/// A mock `TokenGeneratorInterface`.
#[derive(Debug, Default)]
pub struct MockGenerator {
    /// `->willReturn()` of `generateToken`.
    pub token: Mutex<String>,
    /// The number of `generateToken()` calls.
    pub calls: Mutex<usize>,
}

impl MockGenerator {
    pub fn will_return(&self, token: &str) {
        token.clone_into(&mut lock(&self.token));
    }

    pub fn call_count(&self) -> usize {
        *lock(&self.calls)
    }
}

impl TokenGeneratorInterface for MockGenerator {
    fn generate_token(&self) -> Result<String, Error> {
        *lock(&self.calls) += 1;
        Ok(lock(&self.token).clone())
    }
}

/// A mock `TokenStorageInterface`.
#[derive(Debug, Default)]
pub struct MockStorage {
    has: Mutex<bool>,
    get: Mutex<String>,
    remove: Mutex<Option<String>>,
    calls: Mutex<Vec<(&'static str, Vec<String>)>>,
}

impl MockStorage {
    /// `->method('hasToken')->willReturn($has)`.
    pub fn has_returns(&self, has: bool) {
        *lock(&self.has) = has;
    }

    /// `->method('getToken')->willReturn($token)`.
    pub fn get_returns(&self, token: &str) {
        token.clone_into(&mut lock(&self.get));
    }

    /// `->method('removeToken')->willReturn($token)`.
    pub fn remove_returns(&self, token: &str) {
        *lock(&self.remove) = Some(token.to_owned());
    }

    /// The arguments of each call of `method`.
    pub fn calls(&self, method: &str) -> Vec<Vec<String>> {
        lock(&self.calls)
            .iter()
            .filter(|(m, _)| *m == method)
            .map(|(_, arguments)| arguments.clone())
            .collect()
    }

    /// `->expects($this->exactly($count))->method($method)->with(...$arguments)`.
    pub fn assert_called(&self, method: &str, count: usize, arguments: &[&str]) {
        let calls = self.calls(method);
        assert_eq!(count, calls.len(), "{method} calls: {calls:?}");
        for call in calls {
            assert_eq!(arguments, call.as_slice(), "{method} arguments");
        }
    }

    fn record(&self, method: &'static str, arguments: &[&str]) {
        lock(&self.calls).push((method, arguments.iter().map(|a| (*a).to_owned()).collect()));
    }
}

impl TokenStorageInterface for MockStorage {
    fn get_token(&self, token_id: &str) -> Result<String, Error> {
        self.record("getToken", &[token_id]);
        Ok(lock(&self.get).clone())
    }

    fn set_token(&self, token_id: &str, token: &str) -> Result<(), Error> {
        self.record("setToken", &[token_id, token]);
        Ok(())
    }

    fn remove_token(&self, token_id: &str) -> Result<Option<String>, Error> {
        self.record("removeToken", &[token_id]);
        Ok(lock(&self.remove).clone())
    }

    fn has_token(&self, token_id: &str) -> Result<bool, Error> {
        self.record("hasToken", &[token_id]);
        Ok(*lock(&self.has))
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// `$this->createMock(LoggerInterface::class)`: records each call.
#[derive(Debug, Default)]
pub struct MockLogger(Mutex<Vec<(LogLevel, String)>>);

impl MockLogger {
    /// `->expects($this->once())->method($level)->with($message)`: one
    /// call at the level, with the message.
    pub fn assert_once(&self, level: LogLevel, message: &str) {
        let calls: Vec<String> = lock(&self.0)
            .iter()
            .filter(|(l, _)| *l == level)
            .map(|(_, m)| m.clone())
            .collect();
        assert_eq!(calls, [message], "the {level:?} calls");
    }

    /// Forgets the calls (a new expectation).
    pub fn reset(&self) {
        lock(&self.0).clear();
    }
}

impl LoggerInterface for MockLogger {
    fn log(&self, level: LogLevel, message: &str, _context: Context) {
        lock(&self.0).push((level, message.to_owned()));
    }
}

/// `$this->createMock(Session::class)` with `isStarted()` returning a
/// fixed answer; records `set()` calls. The other methods return their
/// type's default.
#[derive(Debug, Default)]
pub struct MockSession {
    pub started: bool,
    pub sets: Mutex<Vec<(String, Value)>>,
}

impl SessionInterface for MockSession {
    fn start(&self) -> HttpResult<bool> {
        Ok(false)
    }
    fn get_id(&self) -> String {
        String::new()
    }
    fn set_id(&self, _id: &str) -> HttpResult<()> {
        Ok(())
    }
    fn get_name(&self) -> String {
        String::new()
    }
    fn set_name(&self, _name: &str) -> HttpResult<()> {
        Ok(())
    }
    fn invalidate(&self, _lifetime: Option<i64>) -> HttpResult<bool> {
        Ok(false)
    }
    fn migrate(&self, _destroy: bool, _lifetime: Option<i64>) -> HttpResult<bool> {
        Ok(false)
    }
    fn save(&self) -> HttpResult<()> {
        Ok(())
    }
    fn has(&self, _name: &str) -> HttpResult<bool> {
        Ok(false)
    }
    fn get(&self, _name: &str, _default: Value) -> HttpResult<Value> {
        Ok(Value::Null)
    }
    fn set(&self, name: &str, value: Value) -> HttpResult<()> {
        lock(&self.sets).push((name.to_owned(), value));
        Ok(())
    }
    fn all(&self) -> HttpResult<PhpArray> {
        Ok(PhpArray::new())
    }
    fn replace(&self, _attributes: &PhpArray) -> HttpResult<()> {
        Ok(())
    }
    fn remove(&self, _name: &str) -> HttpResult<Value> {
        Ok(Value::Null)
    }
    fn clear(&self) -> HttpResult<()> {
        Ok(())
    }
    fn is_started(&self) -> bool {
        self.started
    }
    fn register_bag(&self, _bag: Arc<dyn SessionBagInterface>) -> HttpResult<()> {
        Ok(())
    }
    fn get_bag(&self, _name: &str) -> HttpResult<Arc<dyn SessionBagInterface>> {
        Err(HttpError::new(Class::PhpLogic, "a mock has no bag"))
    }
    fn get_metadata_bag(&self) -> Arc<MetadataBag> {
        Arc::new(MetadataBag::default())
    }
}

/// `$this->createStub(HttpKernelInterface::class)`.
pub struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(Response::default()))
    }
}
