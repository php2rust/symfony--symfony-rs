//! Port of `Tests/EventListener/CheckRememberMeConditionsListenerTest.php`.
//!
//! Upstream: symfony/security-http Tests/EventListener/CheckRememberMeConditionsListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value};
use php2rs_rustfony_security_http::authenticator::passport::Passport;
use php2rs_rustfony_security_http::authenticator::passport::badge::{
    BadgeRef, RememberMeBadge, UserBadge, remember_me_badge,
};
use php2rs_rustfony_security_http::event::LoginSuccessEvent;
use php2rs_rustfony_security_http::event_listener::CheckRememberMeConditionsListener;
use rstest::rstest;
use symfony_http_foundation::request::{Content, Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_security_core::authentication::token::NullToken;
use symfony_security_core::user::{InMemoryUser, UserRef};

use crate::fixtures::DummyAuthenticator;

/// `setUp()`.
fn listener() -> CheckRememberMeConditionsListener {
    CheckRememberMeConditionsListener::new(false, None, None)
}

/// `createHttpRequest()`.
fn create_http_request() -> RequestHandle {
    let request = Handle::new(Request::create("/login").unwrap());
    request.with_mut(|r| {
        r.request_mut()
            .set("_remember_me", Value::Bool(true))
            .unwrap();
    });
    request
}

/// `createJsonRequest($content)`.
fn create_json_request(content: &str) -> RequestHandle {
    let request = Handle::new(
        Request::create_with(
            "/login",
            Create {
                method: Some("POST".into()),
                content: Content::String(content.into()),
                ..Create::default()
            },
        )
        .unwrap(),
    );
    request.with_mut(|r| {
        r.headers_mut()
            .add([("Content-Type", "application/json")])
            .unwrap();
    });
    request
}

/// `new RememberMeBadge(['_remember_me' => $value])`.
fn badge(value: Value) -> Arc<RememberMeBadge> {
    Arc::new(RememberMeBadge::new(PhpArray::from_iter([(
        "_remember_me",
        value,
    )])))
}

/// `createPassport($badges)`.
fn create_passport(badges: Option<Vec<BadgeRef>>) -> Passport {
    Passport::self_validating(
        UserBadge::with_loader("test", |username, _| {
            Ok(Some(
                Arc::new(InMemoryUser::new(Some(username), None, Vec::new(), true)?) as UserRef,
            ))
        })
        .unwrap(),
        badges.unwrap_or_else(|| vec![badge(Value::Bool(true))]),
    )
}

/// `createLoginSuccessfulEvent($passport)`.
fn create_login_successful_event(passport: Passport, request: RequestHandle) -> LoginSuccessEvent {
    LoginSuccessEvent::new(
        DummyAuthenticator::shared(),
        passport,
        NullToken::new_ref(),
        request,
        Some(Handle::new(Response::default())),
        "main_firewall",
        None,
    )
}

/// The passport's `RememberMeBadge`, after the listener ran.
fn run(request: RequestHandle, passport: Passport) -> Option<Arc<RememberMeBadge>> {
    let mut event = create_login_successful_event(passport, request);
    listener().on_successful_login(&mut event).unwrap();
    event
        .get_passport()
        .badge::<RememberMeBadge>(remember_me_badge::CLASS)
}

#[test]
fn testSuccessfulHttpLoginWithoutSupportingAuthenticator() {
    let request = create_http_request();

    let passport = create_passport(Some(Vec::new()));

    assert!(run(request, passport).is_none());
}

#[test]
fn testSuccessfulJsonLoginWithoutSupportingAuthenticator() {
    let request = create_json_request(r#"{"_remember_me":true}"#);

    let passport = create_passport(Some(Vec::new()));

    assert!(run(request, passport).is_none());
}

#[test]
fn testSuccessfulLoginWithoutRequestParameter() {
    let request = Handle::new(Request::create("/login").unwrap());
    let passport = create_passport(Some(vec![Arc::new(RememberMeBadge::new(PhpArray::new()))]));

    assert!(!run(request, passport).unwrap().is_enabled());
}

#[test]
fn testSuccessfulHttpLoginWhenRememberMeAlwaysIsTrue() {
    let request = create_http_request();

    let passport = create_passport(None);

    assert!(run(request, passport).unwrap().is_enabled());
}

#[test]
fn testSuccessfulJsonLoginWhenRememberMeAlwaysIsTrue() {
    let request = create_json_request(r#"{"_remember_me":true}"#);

    let passport = create_passport(None);

    assert!(run(request, passport).unwrap().is_enabled());
}

/// `provideRememberMeOptInValues()`.
#[rstest]
#[case::string_true(Value::from("true"))]
#[case::one(Value::from("1"))]
#[case::on(Value::from("on"))]
#[case::yes(Value::from("yes"))]
#[case::bool_true(Value::Bool(true))]
fn testSuccessfulHttpLoginWithOptInRequestParameter(#[case] opt_in_value: Value) {
    let request = create_http_request();

    request.with_mut(|r| r.request_mut().set("_remember_me", opt_in_value).unwrap());
    let passport = create_passport(None);

    assert!(run(request, passport).unwrap().is_enabled());
}

/// `provideRememberMeOptInValues()`.
#[rstest]
#[case::string_true(Value::from("true"), r#"{"_remember_me":"true"}"#)]
#[case::one(Value::from("1"), r#"{"_remember_me":"1"}"#)]
#[case::on(Value::from("on"), r#"{"_remember_me":"on"}"#)]
#[case::yes(Value::from("yes"), r#"{"_remember_me":"yes"}"#)]
#[case::bool_true(Value::Bool(true), r#"{"_remember_me":true}"#)]
fn testSuccessfulJsonLoginWithOptInRequestParameter(
    #[case] opt_in_value: Value,
    #[case] json: &str,
) {
    let request = create_json_request(json);

    let passport = create_passport(Some(vec![badge(opt_in_value)]));

    assert!(run(request, passport).unwrap().is_enabled());
}
