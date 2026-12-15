//! Port of `Tests/Authentication/AuthenticationUtilsTest.php`.
//!
//! Upstream: symfony/security-http Tests/Authentication/AuthenticationUtilsTest.php

use php_value::{Handle, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_security_core::Error;
use symfony_security_core::exception::Class;
use symfony_security_core::exception_object::ExceptionObject;
use symfony_security_http::authentication::AuthenticationUtils;
use symfony_security_http::security_request_attributes::SecurityRequestAttributes;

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
