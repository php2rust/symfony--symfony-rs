//! Port of `Tests/Authentication/Token/Storage/UsageTrackingTokenStorageTest.php`.
//!
//! The session stub of `testGetTokenTracksUsageEnabledByTheInitializer`
//! that counts `getMetadataBag()` calls is a session whose usage index
//! counts them.
//!
//! Upstream: symfony/security-core Tests/Authentication/Token/Storage/UsageTrackingTokenStorageTest.php

use std::sync::Arc;
use std::sync::atomic::Ordering;

use php2rs_compatibility_tools::value::Handle;
use php2rs_rustfony_security_core::authentication::token::NullToken;
use php2rs_rustfony_security_core::authentication::token::storage::{
    TokenStorage, TokenStorageInterface, UsageTrackingTokenStorage,
};
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::session::Session;
use symfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;

/// A request stack whose main request has a new session.
fn request_stack() -> (RequestStack, Arc<Session>) {
    let storage = Arc::new(MockArraySessionStorage::new("MOCKSESSID", None));
    let session = Arc::new(Session::new(storage, None, None, None).unwrap());
    let mut request = Request::new(Parameters::default()).unwrap();
    request.set_session(session.clone());
    let request_stack = RequestStack::default();
    request_stack.push(Handle::new(request));
    (request_stack, session)
}

fn usage_index(session: &Session) -> i64 {
    session.get_usage_index().load(Ordering::SeqCst)
}

fn same(
    a: Option<php2rs_rustfony_security_core::authentication::token::TokenRef>,
    b: &php2rs_rustfony_security_core::authentication::token::TokenRef,
) -> bool {
    a.is_some_and(|a| Arc::ptr_eq(&a, b))
}

#[test]
fn testGetSetToken() {
    let token_storage = Arc::new(TokenStorage::new());
    let (request_stack, session) = request_stack();
    let tracking_storage = UsageTrackingTokenStorage::new(token_storage.clone(), request_stack);

    assert!(tracking_storage.get_token().unwrap().is_none());
    let token = NullToken::new_ref();

    tracking_storage.set_token(Some(token.clone())).unwrap();
    assert!(same(tracking_storage.get_token().unwrap(), &token));
    assert!(same(token_storage.get_token().unwrap(), &token));
    assert_eq!(usage_index(&session), 0);

    tracking_storage.enable_usage_tracking();
    assert!(same(tracking_storage.get_token().unwrap(), &token));
    assert_eq!(usage_index(&session), 1);

    tracking_storage.disable_usage_tracking();
    assert!(same(tracking_storage.get_token().unwrap(), &token));
    assert_eq!(usage_index(&session), 1);
}

#[test]
fn testGetTokenTracksUsageEnabledByTheInitializer() {
    let (request_stack, session) = request_stack();
    let token_storage = Arc::new(TokenStorage::new());
    let tracking_storage = Arc::new(UsageTrackingTokenStorage::new(
        token_storage.clone(),
        request_stack,
    ));
    let token = NullToken::new_ref();

    let (storage, tracking, initial) = (
        token_storage.clone(),
        tracking_storage.clone(),
        token.clone(),
    );
    token_storage.set_initializer(Some(Box::new(move || {
        tracking.enable_usage_tracking();
        storage.set_token(Some(initial))
    })));

    assert!(same(tracking_storage.get_token().unwrap(), &token));
    assert_eq!(usage_index(&session), 1);
}

#[test]
fn testWithoutMainRequest() {
    let tracking_storage =
        UsageTrackingTokenStorage::new(Arc::new(TokenStorage::new()), RequestStack::default());
    tracking_storage.enable_usage_tracking();

    assert!(tracking_storage.get_token().unwrap().is_none());
}
