//! Port of Tests/SameOriginCsrfTokenManagerTest.php. The logger is a mock
//! that records its calls; `expects($this->once())->method($level)
//! ->with($message)` is [`MockLogger::assert_once`].
//!
//! Upstream: symfony/security-csrf Tests/SameOriginCsrfTokenManagerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, Value};
use php2rs_rustfony_security_csrf::{
    CheckHeader, CsrfToken, CsrfTokenManagerInterface, Error, SameOriginCsrfTokenManager,
};
use psr_log::{LogLevel, NullLogger};
use symfony_http_foundation::exception::Error as HttpError;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;
use symfony_http_foundation::session::Session;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::ResponseEvent;
use symfony_http_kernel::http_kernel::HttpKernelInterface;

use crate::mocks::{MockLogger, StubKernel};

/// `new SameOriginCsrfTokenManager($requestStack, $logger, null, [],
/// $checkHeader)`.
fn manager(
    request_stack: &RequestStack,
    logger: &Arc<MockLogger>,
    check_header: CheckHeader,
) -> Result<SameOriginCsrfTokenManager, Error> {
    SameOriginCsrfTokenManager::new(
        request_stack.clone(),
        Some(logger.clone()),
        None,
        &[],
        check_header,
        None,
    )
}

/// `new SameOriginCsrfTokenManager(new RequestStack(), new NullLogger())`.
fn null_logger_manager() -> Result<SameOriginCsrfTokenManager, Error> {
    SameOriginCsrfTokenManager::new(
        RequestStack::default(),
        Some(Arc::new(NullLogger)),
        None,
        &[],
        CheckHeader::NoHeader,
        None,
    )
}

/// A request stack with `$request` pushed.
fn stack(request: &RequestHandle) -> RequestStack {
    let request_stack = RequestStack::default();
    request_stack.push(request.clone());
    request_stack
}

/// `$request->headers->set($name, $value)`.
fn set_header(request: &RequestHandle, name: &str, value: &str) -> Result<(), HttpError> {
    request.with_mut(|r| r.headers_mut().set(name.as_bytes(), value, true))
}

/// `$request->cookies->set($name, $value)`.
fn set_cookie(request: &RequestHandle, name: &str, value: &str) -> Result<(), HttpError> {
    request.with_mut(|r| r.cookies_mut().set(name, Value::from(value)))
}

/// `$request->getSchemeAndHttpHost()`.
fn scheme_and_http_host(request: &RequestHandle) -> Result<String, HttpError> {
    request.with_mut(|r| Ok(r.get_scheme_and_http_host()?.to_string_lossy().into_owned()))
}

/// `$request->attributes->get('csrf-token')`.
fn strategy(request: &RequestHandle) -> Value {
    request.with(|r| r.attributes().get("csrf-token", Value::Null))
}

/// `new Session(new MockArraySessionStorage($name))`.
fn session(name: Option<&str>) -> Result<Arc<Session>, HttpError> {
    Ok(Arc::new(Session::new(
        Arc::new(MockArraySessionStorage::new(
            name.unwrap_or("MOCKSESSID"),
            None,
        )),
        None,
        None,
        None,
    )?))
}

/// `new Request([], [], ['csrf-token' => 2], ['csrf-token_test' =>
/// 'csrf-token'])`.
fn request_with_cookie() -> Result<RequestHandle, HttpError> {
    Ok(Handle::new(Request::new(Parameters {
        attributes: arr!["csrf-token" => 2_i64],
        cookies: arr!["csrf-token_test" => "csrf-token"],
        ..Parameters::default()
    })?))
}

fn response() -> Result<ResponseHandle, HttpError> {
    Ok(Handle::new(Response::new(
        None::<&str>,
        200,
        ResponseHeaderBag::empty(),
    )?))
}

fn a24() -> String {
    "a".repeat(24)
}

#[test]
fn testInvalidCookieName() {
    let result = SameOriginCsrfTokenManager::new(
        RequestStack::default(),
        Some(Arc::new(NullLogger)),
        None,
        &[],
        CheckHeader::NoHeader,
        Some(""),
    );
    assert!(matches!(result, Err(Error::PhpInvalidArgument(_))));
}

#[test]
fn testInvalidCookieNameCharacters() {
    let result = SameOriginCsrfTokenManager::new(
        RequestStack::default(),
        Some(Arc::new(NullLogger)),
        None,
        &[],
        CheckHeader::NoHeader,
        Some("invalid name!"),
    );
    assert!(matches!(result, Err(Error::PhpInvalidArgument(_))));
}

#[test]
fn testGetToken() {
    let csrf_token_manager = null_logger_manager().unwrap();
    let token_id = "test_token";
    let token = csrf_token_manager.get_token(token_id).unwrap();

    assert_eq!(token_id, token.get_id());
}

#[test]
fn testNoRequest() {
    let logger = Arc::new(MockLogger::default());
    let csrf_token_manager =
        manager(&RequestStack::default(), &logger, CheckHeader::NoHeader).unwrap();
    let token = CsrfToken::new("test_token", Some("test_value"));

    assert!(!csrf_token_manager.is_token_valid(&token).unwrap());
    logger.assert_once(LogLevel::Error, "CSRF validation failed: No request found.");
}

#[test]
fn testInvalidTokenLength() {
    let logger = Arc::new(MockLogger::default());
    let request = Handle::new(Request::default());
    let csrf_token_manager = manager(&stack(&request), &logger, CheckHeader::NoHeader).unwrap();

    let token = CsrfToken::new("test_token", Some(""));

    assert!(!csrf_token_manager.is_token_valid(&token).unwrap());
    logger.assert_once(LogLevel::Warning, "Invalid double-submit CSRF token.");
}

#[test]
fn testInvalidOrigin() {
    let request = Handle::new(Request::default());
    set_header(&request, "Origin", "http://malicious.com").unwrap();
    let logger = Arc::new(MockLogger::default());
    let csrf_token_manager = manager(&stack(&request), &logger, CheckHeader::NoHeader).unwrap();

    let token = CsrfToken::new("test_token", Some(&a24()));

    assert!(!csrf_token_manager.is_token_valid(&token).unwrap());
    logger.assert_once(
        LogLevel::Warning,
        "CSRF validation failed: origin info doesn't match.",
    );
}

#[test]
fn testValidOrigin() {
    let request = Handle::new(Request::default());
    set_header(&request, "Origin", &scheme_and_http_host(&request).unwrap()).unwrap();
    let logger = Arc::new(MockLogger::default());
    let csrf_token_manager = manager(&stack(&request), &logger, CheckHeader::NoHeader).unwrap();

    let token = CsrfToken::new("test_token", Some(&a24()));

    assert!(csrf_token_manager.is_token_valid(&token).unwrap());
    logger.assert_once(
        LogLevel::Debug,
        "CSRF validation accepted using origin info.",
    );
    assert!(Value::from(1_i64 | (1 << 8)).identical(&strategy(&request)));
}

#[test]
fn testValidRefererInvalidOrigin() {
    let request = Handle::new(Request::default());
    set_header(&request, "Origin", "http://localhost:1234").unwrap();
    set_header(
        &request,
        "Referer",
        &scheme_and_http_host(&request).unwrap(),
    )
    .unwrap();
    let logger = Arc::new(MockLogger::default());
    let csrf_token_manager = manager(&stack(&request), &logger, CheckHeader::NoHeader).unwrap();

    let token = CsrfToken::new("test_token", Some(&a24()));

    assert!(csrf_token_manager.is_token_valid(&token).unwrap());
    logger.assert_once(
        LogLevel::Debug,
        "CSRF validation accepted using origin info.",
    );
    assert!(Value::from(1_i64 | (1 << 8)).identical(&strategy(&request)));
}

#[test]
fn testSecFetchSiteSameOrigin() {
    let request = Handle::new(Request::default());
    set_header(&request, "Sec-Fetch-Site", "same-origin").unwrap();
    let logger = Arc::new(MockLogger::default());
    let csrf_token_manager = manager(&stack(&request), &logger, CheckHeader::NoHeader).unwrap();

    let token = CsrfToken::new("test_token", Some(&a24()));

    assert!(csrf_token_manager.is_token_valid(&token).unwrap());
    logger.assert_once(
        LogLevel::Debug,
        "CSRF validation accepted using origin info.",
    );
    assert!(Value::from(1_i64 | (1 << 8)).identical(&strategy(&request)));
}

#[test]
fn testSecFetchSiteCrossSite() {
    let request = Handle::new(Request::default());
    set_header(&request, "Sec-Fetch-Site", "cross-site").unwrap();
    let logger = Arc::new(MockLogger::default());
    let csrf_token_manager = manager(&stack(&request), &logger, CheckHeader::NoHeader).unwrap();

    let token = CsrfToken::new("test_token", Some(&a24()));

    assert!(!csrf_token_manager.is_token_valid(&token).unwrap());
    logger.assert_once(
        LogLevel::Warning,
        "CSRF validation failed: origin info doesn't match.",
    );
}

#[test]
fn testValidOriginAfterDoubleSubmit() {
    let session = session(Some("sess")).unwrap();
    let request = Handle::new(Request::default());
    request.with_mut(|r| r.set_session(session.clone()));
    set_header(&request, "Origin", &scheme_and_http_host(&request).unwrap()).unwrap();
    set_cookie(&request, "sess", "id").unwrap();
    let logger = Arc::new(MockLogger::default());
    let csrf_token_manager = manager(&stack(&request), &logger, CheckHeader::NoHeader).unwrap();

    let token = CsrfToken::new("test_token", Some(&a24()));

    session.set("csrf-token", Value::from(2_i64 << 8)).unwrap();
    assert!(!csrf_token_manager.is_token_valid(&token).unwrap());
    logger.assert_once(
        LogLevel::Warning,
        "CSRF validation failed: double-submit info was used in a previous request but is now missing.",
    );
}

#[test]
fn testMissingPreviousOrigin() {
    let session = session(Some("sess")).unwrap();
    let request = Handle::new(Request::default());
    set_cookie(&request, &format!("csrf-token_{}", a24()), "csrf-token").unwrap();
    request.with_mut(|r| r.set_session(session.clone()));
    set_cookie(&request, "sess", "id").unwrap();
    let logger = Arc::new(MockLogger::default());
    let csrf_token_manager = manager(&stack(&request), &logger, CheckHeader::NoHeader).unwrap();

    let token = CsrfToken::new("test_token", Some(&a24()));

    session.set("csrf-token", Value::from(1_i64 << 8)).unwrap();
    assert!(!csrf_token_manager.is_token_valid(&token).unwrap());
    logger.assert_once(
        LogLevel::Warning,
        "CSRF validation failed: origin info was used in a previous request but is now missing.",
    );
}

#[test]
fn testValidDoubleSubmit() {
    let request = Handle::new(Request::default());
    set_cookie(&request, &format!("csrf-token_{}", a24()), "csrf-token").unwrap();
    let logger = Arc::new(MockLogger::default());
    let csrf_token_manager = manager(&stack(&request), &logger, CheckHeader::NoHeader).unwrap();

    let token = CsrfToken::new("test_token", Some(&a24()));

    assert!(csrf_token_manager.is_token_valid(&token).unwrap());
    logger.assert_once(
        LogLevel::Debug,
        "CSRF validation accepted using double-submit info.",
    );
    assert!(Value::from(2_i64 << 8).identical(&strategy(&request)));
}

#[test]
fn testCheckOnlyHeader() {
    let request = Handle::new(Request::default());
    let token_value = a24();
    set_header(&request, "csrf-token", &token_value).unwrap();
    let logger = Arc::new(MockLogger::default());
    let csrf_token_manager = manager(&stack(&request), &logger, CheckHeader::OnlyHeader).unwrap();

    let token = CsrfToken::new("test_token", Some(&token_value));

    assert!(csrf_token_manager.is_token_valid(&token).unwrap());
    logger.assert_once(
        LogLevel::Debug,
        "CSRF validation accepted using double-submit info.",
    );
    let cookie = request.with(|r| {
        r.cookies()
            .get(&format!("csrf-token_{token_value}"), Value::Null)
            .unwrap()
    });
    assert!(Value::from("csrf-token").identical(&cookie));

    logger.reset();
    assert!(
        !csrf_token_manager
            .is_token_valid(&CsrfToken::new("test_token", Some(&"b".repeat(24))))
            .unwrap()
    );
    logger.assert_once(
        LogLevel::Warning,
        "CSRF validation failed: wrong token found in header info.",
    );
}

#[test]
fn testValidOriginMissingDoubleSubmit() {
    for check_header in [0, 1, 2] {
        let request = Handle::new(Request::default());
        let token_value = a24();
        set_header(&request, "Origin", &scheme_and_http_host(&request).unwrap()).unwrap();
        let logger = Arc::new(MockLogger::default());
        let csrf_token_manager = manager(
            &stack(&request),
            &logger,
            CheckHeader::from_value(check_header).unwrap(),
        )
        .unwrap();

        let token = CsrfToken::new("test_token", Some(&token_value));

        assert!(csrf_token_manager.is_token_valid(&token).unwrap());
        logger.assert_once(
            LogLevel::Debug,
            "CSRF validation accepted using origin info.",
        );
    }
}

#[test]
fn testMissingEverything() {
    let request = Handle::new(Request::default());
    let logger = Arc::new(MockLogger::default());
    let csrf_token_manager = manager(&stack(&request), &logger, CheckHeader::NoHeader).unwrap();

    let token = CsrfToken::new("test_token", Some(&a24()));

    assert!(!csrf_token_manager.is_token_valid(&token).unwrap());
    logger.assert_once(
        LogLevel::Warning,
        "CSRF validation failed: double-submit and origin info not found.",
    );
}

#[test]
fn testClearCookies() {
    let csrf_token_manager = null_logger_manager().unwrap();

    let request = request_with_cookie().unwrap();
    let response = response().unwrap();

    csrf_token_manager
        .clear_cookies(&request, &response)
        .unwrap();

    assert!(response.with(|r| r.headers().has("Set-Cookie")));
}

#[test]
fn testPersistStrategyWithStartedSession() {
    let session = session(None).unwrap();
    session.start().unwrap();

    let request = Handle::new(Request::default());
    request.with_mut(|r| {
        r.set_session(session.clone());
        r.attributes_mut()
            .set("csrf-token", Value::from(2_i64 << 8));
    });

    let csrf_token_manager = null_logger_manager().unwrap();

    csrf_token_manager.persist_strategy(&request).unwrap();
    assert!(Value::from(2_i64 << 8).identical(&session.get("csrf-token", Value::Null).unwrap()));
}

#[test]
fn testPersistStrategyWithSessionNotStarted() {
    let session = session(None).unwrap();

    let request = Handle::new(Request::default());
    request.with_mut(|r| {
        r.set_session(session.clone());
        r.attributes_mut()
            .set("csrf-token", Value::from(2_i64 << 8));
    });

    let csrf_token_manager = null_logger_manager().unwrap();
    csrf_token_manager.persist_strategy(&request).unwrap();

    assert!(session.all().unwrap().is_empty());
}

#[test]
fn testOnKernelResponse() {
    let csrf_token_manager = null_logger_manager().unwrap();

    let request = request_with_cookie().unwrap();
    let response = response().unwrap();
    let event = ResponseEvent::new(
        Arc::new(StubKernel),
        request,
        <dyn HttpKernelInterface>::MAIN_REQUEST,
        response.clone(),
        None,
    );

    csrf_token_manager.on_kernel_response(&event).unwrap();

    assert!(response.with(|r| r.headers().has("Set-Cookie")));
}
