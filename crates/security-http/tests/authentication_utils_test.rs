//! Port of `Tests/Authentication/AuthenticationUtilsTest.php`.
//!
//! Upstream: symfony/security-http Tests/Authentication/AuthenticationUtilsTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, Value, php_array};
use php2rs_rustfony_security_http::authentication::AuthenticationUtils;
use php2rs_rustfony_security_http::security_request_attributes::SecurityRequestAttributes;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::session::Session;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;
use symfony_security_core::Error;
use symfony_security_core::exception::Class;
use symfony_security_core::exception_object::ExceptionObject;

use crate::common::mock_session;

/// `new AuthenticationException()`.
fn authentication_error() -> Value {
    ExceptionObject::value(Error::new(Class::Authentication, ""))
}

/// `Request::create('/')`.
fn request() -> Request {
    Request::create("/").unwrap()
}

/// `new AuthenticationUtils($requestStack)` over a stack with `request`.
fn utils(request: Request) -> (RequestHandle, AuthenticationUtils) {
    let request = Handle::new(request);
    let request_stack = RequestStack::default();
    request_stack.push(request.clone());
    (request, AuthenticationUtils::new(request_stack))
}

#[test]
fn testLastAuthenticationErrorWhenRequestHasAttribute() {
    let authentication_error = authentication_error();
    let mut request = request();
    request.attributes_mut().set(
        SecurityRequestAttributes::AUTHENTICATION_ERROR,
        authentication_error.clone(),
    );

    let (_, utils) = utils(request);
    let error = utils.get_last_authentication_error(true).unwrap().unwrap();
    assert!(authentication_error.identical(&error));
}

#[test]
fn testLastAuthenticationErrorInSession() {
    let authentication_error = authentication_error();

    let mut request = request();

    let session = mock_session();
    session
        .set(
            SecurityRequestAttributes::AUTHENTICATION_ERROR,
            authentication_error.clone(),
        )
        .unwrap();
    request.set_session(session.clone());

    let (_, utils) = utils(request);
    let error = utils.get_last_authentication_error(true).unwrap().unwrap();
    assert!(authentication_error.identical(&error));
    assert!(
        !session
            .has(SecurityRequestAttributes::AUTHENTICATION_ERROR)
            .unwrap()
    );
}

#[test]
fn testLastAuthenticationErrorInSessionWithoutClearing() {
    let authentication_error = authentication_error();

    let mut request = request();

    let session = mock_session();
    session
        .set(
            SecurityRequestAttributes::AUTHENTICATION_ERROR,
            authentication_error.clone(),
        )
        .unwrap();
    request.set_session(session.clone());

    let (_, utils) = utils(request);
    let error = utils.get_last_authentication_error(false).unwrap().unwrap();
    assert!(authentication_error.identical(&error));
    assert!(
        session
            .has(SecurityRequestAttributes::AUTHENTICATION_ERROR)
            .unwrap()
    );
}

#[test]
fn testLastUserNameIsDefinedButNull() {
    let mut request = request();
    request
        .attributes_mut()
        .set(SecurityRequestAttributes::LAST_USERNAME, Value::Null);

    let (_, utils) = utils(request);
    assert!(Value::from("").identical(&utils.get_last_username().unwrap()));
}

#[test]
fn testLastUserNameIsDefined() {
    let mut request = request();
    request.attributes_mut().set(
        SecurityRequestAttributes::LAST_USERNAME,
        Value::from("user"),
    );

    let (_, utils) = utils(request);
    assert!(Value::from("user").identical(&utils.get_last_username().unwrap()));
}

#[test]
fn testLastUserNameIsDefinedInSessionButNull() {
    let mut request = request();

    let session = mock_session();
    session
        .set(SecurityRequestAttributes::LAST_USERNAME, Value::Null)
        .unwrap();
    request.set_session(session);

    let (_, utils) = utils(request);
    assert!(Value::from("").identical(&utils.get_last_username().unwrap()));
}

#[test]
fn testLastUserNameIsDefinedInSession() {
    let mut request = request();

    let session = mock_session();
    session
        .set(
            SecurityRequestAttributes::LAST_USERNAME,
            Value::from("user"),
        )
        .unwrap();
    request.set_session(session);

    let (_, utils) = utils(request);
    assert!(Value::from("user").identical(&utils.get_last_username().unwrap()));
}

/// `Request::create('/login')`.
fn login_request() -> Request {
    Request::create("/login").unwrap()
}

/// `new Session($storage)`.
fn session(storage: &Arc<MockArraySessionStorage>) -> Arc<dyn SessionInterface> {
    Arc::new(Session::new(storage.clone(), None, None, None).unwrap())
}

#[test]
fn testNewSessionIsNotStarted() {
    let mut request = login_request();

    let session = mock_session();
    request.set_session(session.clone());

    let (_, utils) = utils(request);
    assert!(utils.get_last_authentication_error(true).unwrap().is_none());
    assert_eq!(Value::from(""), utils.get_last_username().unwrap());
    assert!(utils.get_re_authentication_attribute().unwrap().is_none());
    assert!(!session.is_started());
}

#[test]
fn testSessionOfThePreviousRequestIsRead() {
    let authentication_error = authentication_error();

    let storage = Arc::new(MockArraySessionStorage::new("MOCKSESSID", None));
    storage.set_session_data(&php_array!["_sf2_attributes" => php_array![
        SecurityRequestAttributes::AUTHENTICATION_ERROR => authentication_error.clone(),
        SecurityRequestAttributes::LAST_USERNAME => "user",
        SecurityRequestAttributes::RE_AUTHENTICATION_ATTRIBUTE => "IS_AUTHENTICATED_RECENTLY",
    ]]);

    let mut request = Request::create_with(
        "/login",
        Create {
            cookies: php_array!["MOCKSESSID" => "session-id"],
            ..Create::default()
        },
    )
    .unwrap();
    request.set_session_factory(Arc::new(move |_| Ok(Some(session(&storage)))));

    let (_, utils) = utils(request);
    let error = utils.get_last_authentication_error(true).unwrap().unwrap();
    assert!(authentication_error.identical(&error));
    assert_eq!(Value::from("user"), utils.get_last_username().unwrap());
    assert_eq!(
        Some("IS_AUTHENTICATED_RECENTLY".to_owned()),
        utils.get_re_authentication_attribute().unwrap()
    );
}

#[test]
fn testSessionWithAnIdButNoCookieIsRead() {
    let storage = Arc::new(MockArraySessionStorage::new("MOCKSESSID", None));
    storage.set_session_data(&php_array!["_sf2_attributes" => php_array![
        SecurityRequestAttributes::LAST_USERNAME => "user",
    ]]);

    let session = session(&storage);
    session.set_id("session-id").unwrap();

    let mut request = login_request();
    request.set_session(session);

    let (_, utils) = utils(request);
    assert_eq!(Value::from("user"), utils.get_last_username().unwrap());
}

#[test]
fn testReAuthenticationAttributeWhenRequestHasAttribute() {
    let mut request = login_request();
    request.attributes_mut().set(
        SecurityRequestAttributes::RE_AUTHENTICATION_ATTRIBUTE,
        Value::from("IS_AUTHENTICATED_RECENTLY"),
    );

    let (_, utils) = utils(request);
    assert_eq!(
        Some("IS_AUTHENTICATED_RECENTLY".to_owned()),
        utils.get_re_authentication_attribute().unwrap()
    );
}

#[test]
fn testReAuthenticationAttributeInSession() {
    let mut request = login_request();

    let session = mock_session();
    session
        .set(
            SecurityRequestAttributes::RE_AUTHENTICATION_ATTRIBUTE,
            Value::from("IS_AUTHENTICATED_VERY_RECENTLY"),
        )
        .unwrap();
    request.set_session(session.clone());

    // a mistyped password sends the user back to the same page, which still has to know
    // what it is asking for; only a successful login ends the re-authentication
    let (_, utils) = utils(request);
    for _ in 0..2 {
        assert_eq!(
            Some("IS_AUTHENTICATED_VERY_RECENTLY".to_owned()),
            utils.get_re_authentication_attribute().unwrap()
        );
    }
    assert!(
        session
            .has(SecurityRequestAttributes::RE_AUTHENTICATION_ATTRIBUTE)
            .unwrap()
    );
}

#[test]
fn testNoReAuthenticationAttribute() {
    let mut request = login_request();
    request.set_session(mock_session());

    let (_, utils) = utils(request);
    assert!(utils.get_re_authentication_attribute().unwrap().is_none());
}
