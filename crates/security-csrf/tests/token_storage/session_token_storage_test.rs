//! Port of TokenStorage/SessionTokenStorageTest.php.
//!
//! Upstream: symfony/security-csrf Tests/TokenStorage/SessionTokenStorageTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_security_csrf::Error;
use php2rs_rustfony_security_csrf::exception::TOKEN_NOT_FOUND;
use php2rs_rustfony_security_csrf::token_storage::{
    ClearableTokenStorageInterface, SessionTokenStorage, TokenStorageInterface,
};
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::session::Session;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;

const SESSION_NAMESPACE: &str = "foobar";

/// `setUp()`: the session and the storage.
fn set_up() -> Result<(Arc<Session>, SessionTokenStorage), Error> {
    let session = Arc::new(Session::new(
        Arc::new(MockArraySessionStorage::new("MOCKSESSID", None)),
        None,
        None,
        None,
    )?);
    let mut request = Request::new(Parameters::default())?;
    request.set_session(session.clone());
    let request_stack = RequestStack::default();
    request_stack.push(php2rs_compatibility_tools::value::Handle::new(request));
    let storage = SessionTokenStorage::new(request_stack, Some(SESSION_NAMESPACE));
    Ok((session, storage))
}

fn key(token_id: &str) -> String {
    format!("{SESSION_NAMESPACE}/{token_id}")
}

fn assert_token_not_found<T: std::fmt::Debug>(result: Result<T, Error>) {
    match result {
        Err(error) => assert!(error.is_a(TOKEN_NOT_FOUND), "{error}"),
        Ok(value) => panic!("expected TokenNotFoundException, got {value:?}"),
    }
}

#[test]
fn testStoreTokenInNotStartedSessionStartsTheSession() -> Result<(), Error> {
    let (session, storage) = set_up()?;
    storage.set_token("token_id", "TOKEN")?;

    assert!(session.is_started());
    Ok(())
}

#[test]
fn testStoreTokenInActiveSession() -> Result<(), Error> {
    let (session, storage) = set_up()?;
    session.start()?;
    storage.set_token("token_id", "TOKEN")?;

    assert!(Value::from("TOKEN").identical(&session.get(&key("token_id"), Value::Null)?));
    Ok(())
}

#[test]
fn testCheckTokenInClosedSession() -> Result<(), Error> {
    let (session, storage) = set_up()?;
    session.set(&key("token_id"), Value::from("RESULT"))?;

    assert!(storage.has_token("token_id")?);
    assert!(session.is_started());
    Ok(())
}

#[test]
fn testCheckTokenInActiveSession() -> Result<(), Error> {
    let (session, storage) = set_up()?;
    session.start()?;
    session.set(&key("token_id"), Value::from("RESULT"))?;

    assert!(storage.has_token("token_id")?);
    Ok(())
}

#[test]
fn testGetExistingTokenFromClosedSession() -> Result<(), Error> {
    let (session, storage) = set_up()?;
    session.set(&key("token_id"), Value::from("RESULT"))?;

    assert_eq!("RESULT", storage.get_token("token_id")?);
    assert!(session.is_started());
    Ok(())
}

#[test]
fn testGetExistingTokenFromActiveSession() -> Result<(), Error> {
    let (session, storage) = set_up()?;
    session.start()?;
    session.set(&key("token_id"), Value::from("RESULT"))?;

    assert_eq!("RESULT", storage.get_token("token_id")?);
    Ok(())
}

#[test]
fn testGetNonExistingTokenFromClosedSession() -> Result<(), Error> {
    let (_session, storage) = set_up()?;

    assert_token_not_found(storage.get_token("token_id"));
    Ok(())
}

#[test]
fn testGetNonExistingTokenFromActiveSession() -> Result<(), Error> {
    let (session, storage) = set_up()?;
    session.start()?;

    assert_token_not_found(storage.get_token("token_id"));
    Ok(())
}

#[test]
fn testRemoveNonExistingTokenFromClosedSession() -> Result<(), Error> {
    let (_session, storage) = set_up()?;

    assert_eq!(None, storage.remove_token("token_id")?);
    Ok(())
}

#[test]
fn testRemoveNonExistingTokenFromActiveSession() -> Result<(), Error> {
    let (session, storage) = set_up()?;
    session.start()?;

    assert_eq!(None, storage.remove_token("token_id")?);
    Ok(())
}

#[test]
fn testRemoveExistingTokenFromClosedSession() -> Result<(), Error> {
    let (session, storage) = set_up()?;
    session.set(&key("token_id"), Value::from("TOKEN"))?;

    assert_eq!(Some("TOKEN".to_owned()), storage.remove_token("token_id")?);
    Ok(())
}

#[test]
fn testRemoveExistingTokenFromActiveSession() -> Result<(), Error> {
    let (session, storage) = set_up()?;
    session.start()?;
    session.set(&key("token_id"), Value::from("TOKEN"))?;

    assert_eq!(Some("TOKEN".to_owned()), storage.remove_token("token_id")?);
    Ok(())
}

#[test]
fn testClearRemovesAllTokensFromTheConfiguredNamespace() -> Result<(), Error> {
    let (session, storage) = set_up()?;
    storage.set_token("foo", "bar")?;
    storage.clear()?;

    assert!(!storage.has_token("foo")?);
    assert!(!session.has(&key("foo"))?);
    Ok(())
}

#[test]
fn testClearDoesNotRemoveSessionValuesFromOtherNamespaces() -> Result<(), Error> {
    let (session, storage) = set_up()?;
    session.set("foo/bar", Value::from("baz"))?;
    storage.clear()?;

    assert!(session.has("foo/bar")?);
    assert!(Value::from("baz").identical(&session.get("foo/bar", Value::Null)?));
    Ok(())
}

#[test]
fn testClearDoesNotRemoveNonNamespacedSessionValues() -> Result<(), Error> {
    let (session, storage) = set_up()?;
    session.set("foo", Value::from("baz"))?;
    storage.clear()?;

    assert!(session.has("foo")?);
    assert!(Value::from("baz").identical(&session.get("foo", Value::Null)?));
    Ok(())
}
