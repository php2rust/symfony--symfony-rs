//! Port of `Tests/Session/SessionAuthenticationStrategyTest.php`.
//!
//! Upstream: symfony/security-http Tests/Session/SessionAuthenticationStrategyTest.php

use std::sync::{Arc, Mutex};

use symfony_http_kernel::exception::{instance_of, message_of};
use symfony_security_core::authentication::token::NullToken;
use symfony_security_csrf::Error;
use symfony_security_csrf::token_storage::token_storage_interface::{
    ClearableTokenStorageInterface, TokenStorageInterface,
};
use symfony_security_http::session::{
    SessionAuthenticationStrategy, SessionAuthenticationStrategyInterface,
};

use crate::common::{RecordingSession, request, request_with_session};

#[test]
fn testSessionIsNotChanged() {
    // a request without a session: getSession() would throw
    let request = request();

    let strategy = SessionAuthenticationStrategy::new(SessionAuthenticationStrategy::NONE, None);
    strategy
        .on_authentication(&request, &NullToken::new_ref())
        .unwrap();
}

#[test]
fn testUnsupportedStrategy() {
    let request = request();

    let strategy = SessionAuthenticationStrategy::new("foo", None);

    let e = strategy
        .on_authentication(&request, &NullToken::new_ref())
        .unwrap_err();
    assert!(instance_of(&*e, "RuntimeException"));
    assert!(
        message_of(&*e)
            .to_string_lossy()
            .contains("Invalid session authentication strategy \"foo\"")
    );
}

#[test]
fn testSessionIsMigrated() {
    let session = RecordingSession::new();

    let strategy = SessionAuthenticationStrategy::new(SessionAuthenticationStrategy::MIGRATE, None);
    strategy
        .on_authentication(
            &request_with_session(session.clone()),
            &NullToken::new_ref(),
        )
        .unwrap();

    assert_eq!(vec![true], *session.migrations.lock().unwrap());
}

#[test]
fn testSessionIsInvalidated() {
    let session = RecordingSession::new();

    let strategy =
        SessionAuthenticationStrategy::new(SessionAuthenticationStrategy::INVALIDATE, None);
    strategy
        .on_authentication(
            &request_with_session(session.clone()),
            &NullToken::new_ref(),
        )
        .unwrap();

    assert_eq!(1, *session.invalidations.lock().unwrap());
}

/// `$this->createMock(ClearableTokenStorageInterface::class)`, counting
/// `clear()` calls.
#[derive(Debug, Default)]
struct MockCsrfStorage {
    clears: Mutex<usize>,
}

impl TokenStorageInterface for MockCsrfStorage {
    fn get_token(&self, _token_id: &str) -> Result<String, Error> {
        Ok(String::new())
    }

    fn set_token(&self, _token_id: &str, _token: &str) -> Result<(), Error> {
        Ok(())
    }

    fn remove_token(&self, _token_id: &str) -> Result<Option<String>, Error> {
        Ok(None)
    }

    fn has_token(&self, _token_id: &str) -> Result<bool, Error> {
        Ok(false)
    }
}

impl ClearableTokenStorageInterface for MockCsrfStorage {
    fn clear(&self) -> Result<(), Error> {
        *self.clears.lock().unwrap() += 1;
        Ok(())
    }
}

#[test]
fn testCsrfTokensAreCleared() {
    let session = RecordingSession::new();

    let csrf_storage = Arc::new(MockCsrfStorage::default());

    let strategy = SessionAuthenticationStrategy::new(
        SessionAuthenticationStrategy::MIGRATE,
        Some(csrf_storage.clone()),
    );
    strategy
        .on_authentication(
            &request_with_session(session.clone()),
            &NullToken::new_ref(),
        )
        .unwrap();

    assert_eq!(vec![true], *session.migrations.lock().unwrap());
    assert_eq!(1, *csrf_storage.clears.lock().unwrap());
}
