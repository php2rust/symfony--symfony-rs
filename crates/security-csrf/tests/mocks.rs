//! `createMock()`/`createStub()` of `TokenGeneratorInterface` and
//! `TokenStorageInterface`: answers set by the test (a stub's defaults
//! otherwise: `false`, `''`, `null`) and the calls they received.
//!
//! Upstream: none

use std::sync::Mutex;

use symfony_security_csrf::Error;
use symfony_security_csrf::token_generator::TokenGeneratorInterface;
use symfony_security_csrf::token_storage::TokenStorageInterface;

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
