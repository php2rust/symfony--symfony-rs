//! Port of TokenStorage/NativeSessionTokenStorageTest.php.
//!
//! Each test runs on its own thread, with its own PHP session and
//! `$_SESSION` (upstream runs each in a separate process).
//!
//! Upstream: symfony/security-csrf Tests/TokenStorage/NativeSessionTokenStorageTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_security_csrf::Error;
use php2rs_rustfony_security_csrf::exception::TOKEN_NOT_FOUND;
use php2rs_rustfony_security_csrf::token_storage::{
    ClearableTokenStorageInterface, NativeSessionTokenStorage, TokenStorageInterface,
};
use symfony_http_foundation::php_session::{
    SessionVar, Status, session_start, session_status, set_session_id, with_session_var,
};

const SESSION_NAMESPACE: &str = "foobar";

/// `setUp()`: `$_SESSION = []` and the storage.
fn set_up() -> NativeSessionTokenStorage {
    set_session(PhpArray::new());
    NativeSessionTokenStorage::new(Some(SESSION_NAMESPACE))
}

/// `$_SESSION = $value`.
fn set_session(value: PhpArray) {
    with_session_var(|var| *var = SessionVar::from_value(Value::from(value)));
}

/// `$_SESSION`.
fn session() -> PhpArray {
    match with_session_var(|var| var.to_value()) {
        Some(Value::Array(array)) => array,
        other => panic!("$_SESSION is {other:?}"),
    }
}

/// `assertSame([SESSION_NAMESPACE => ['token_id' => 'TOKEN']], $_SESSION)`.
fn assert_one_token() {
    let expected = Value::from(arr![SESSION_NAMESPACE => arr!["token_id" => "TOKEN"]]);
    let actual = Value::from(session());
    assert!(expected.identical(&actual), "{actual:?}");
}

#[test]
fn testStoreTokenInClosedSession() -> Result<(), Error> {
    let storage = set_up();
    storage.set_token("token_id", "TOKEN")?;

    assert_one_token();
    Ok(())
}

#[test]
fn testStoreTokenInClosedSessionWithExistingSessionId() -> Result<(), Error> {
    let storage = set_up();
    set_session_id("foobar");
    assert_eq!(Status::None, session_status());

    storage.set_token("token_id", "TOKEN")?;

    assert_eq!(Status::Active, session_status());
    assert_one_token();
    Ok(())
}

#[test]
fn testStoreTokenInActiveSession() -> Result<(), Error> {
    let storage = set_up();
    session_start().map_err(|e| Error::Php("Error", e.to_string()))?;
    storage.set_token("token_id", "TOKEN")?;

    assert_one_token();
    Ok(())
}

#[test]
fn testCheckToken() -> Result<(), Error> {
    let storage = set_up();
    assert!(!storage.has_token("token_id")?);
    storage.set_token("token_id", "TOKEN")?;
    assert!(storage.has_token("token_id")?);
    Ok(())
}

#[test]
fn testGetExistingToken() -> Result<(), Error> {
    let storage = set_up();
    storage.set_token("token_id", "TOKEN")?;
    assert_eq!("TOKEN", storage.get_token("token_id")?);
    Ok(())
}

#[test]
fn testGetNonExistingToken() {
    let storage = set_up();
    match storage.get_token("token_id") {
        Err(error) => assert!(error.is_a(TOKEN_NOT_FOUND), "{error}"),
        Ok(token) => panic!("expected TokenNotFoundException, got {token}"),
    }
}

#[test]
fn testRemoveNonExistingToken() -> Result<(), Error> {
    let storage = set_up();
    assert_eq!(None, storage.remove_token("token_id")?);
    assert!(!storage.has_token("token_id")?);
    Ok(())
}

#[test]
fn testRemoveExistingToken() -> Result<(), Error> {
    let storage = set_up();
    storage.set_token("token_id", "TOKEN")?;

    assert_eq!(Some("TOKEN".to_owned()), storage.remove_token("token_id")?);
    assert!(!storage.has_token("token_id")?);
    Ok(())
}

#[test]
fn testClearRemovesAllTokensFromTheConfiguredNamespace() -> Result<(), Error> {
    let storage = set_up();
    storage.set_token("foo", "bar")?;
    storage.clear()?;

    assert!(!storage.has_token("foo")?);
    assert!(session().get(&Key::from(SESSION_NAMESPACE)).is_none());
    Ok(())
}

#[test]
fn testClearDoesNotRemoveSessionValuesFromOtherNamespaces() -> Result<(), Error> {
    let storage = set_up();
    set_session(arr!["foo" => arr!["bar" => "baz"]]);
    storage.clear()?;

    let Some(Value::Array(foo)) = session().get(&Key::from("foo")).cloned() else {
        panic!("no $_SESSION['foo']");
    };
    assert!(Value::from("baz").identical(foo.get(&Key::from("bar")).unwrap_or(&Value::Null)));
    Ok(())
}

#[test]
fn testClearDoesNotRemoveNonNamespacedSessionValues() -> Result<(), Error> {
    let storage = set_up();
    set_session(arr!["foo" => "baz"]);
    storage.clear()?;

    assert!(Value::from("baz").identical(session().get(&Key::from("foo")).unwrap_or(&Value::Null)));
    Ok(())
}
