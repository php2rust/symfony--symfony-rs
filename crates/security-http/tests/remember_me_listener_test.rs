//! Port of `Tests/EventListener/RememberMeListenerTest.php`.
//!
//! Upstream: symfony/security-http Tests/EventListener/RememberMeListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value};
use php2rs_rustfony_security_http::authenticator::passport::Passport;
use php2rs_rustfony_security_http::authenticator::passport::badge::{
    BadgeRef, RememberMeBadge, UserBadge,
};
use php2rs_rustfony_security_http::event::LoginSuccessEvent;
use php2rs_rustfony_security_http::event_listener::RememberMeListener;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_security_core::authentication::token::NullToken;
use symfony_security_core::user::{InMemoryUser, UserRef};

use crate::common::MockRememberMeHandler;
use crate::fixtures::DummyAuthenticator;

/// `setUp()`.
fn setup() -> (Arc<MockRememberMeHandler>, RememberMeListener) {
    let remember_me_handler = Arc::new(MockRememberMeHandler::default());
    let listener = RememberMeListener::new(remember_me_handler.clone(), None);
    (remember_me_handler, listener)
}

/// `createLoginSuccessfulEvent($passport)`.
fn create_login_successful_event(passport: Passport) -> LoginSuccessEvent {
    let request = Handle::new(Request::create("/login").unwrap());
    request.with_mut(|r| {
        r.request_mut()
            .set("_remember_me", Value::Bool(true))
            .unwrap();
    });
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

/// `createPassport($badges)`.
fn create_passport(badges: Vec<BadgeRef>) -> Passport {
    Passport::self_validating(
        UserBadge::with_loader("test", |username, _| {
            Ok(Some(
                Arc::new(InMemoryUser::new(Some(username), None, Vec::new(), true)?) as UserRef,
            ))
        })
        .unwrap(),
        badges,
    )
}

#[test]
fn testSuccessfulLoginWithoutSupportingAuthenticator() {
    let (remember_me_handler, listener) = setup();

    let mut event = create_login_successful_event(create_passport(Vec::new()));
    listener.on_successful_login(&mut event).unwrap();

    assert_eq!(0, remember_me_handler.created.lock().unwrap().len());
}

#[test]
fn testSuccessfulLoginWithRememberMeDisabled() {
    let (remember_me_handler, listener) = setup();

    let mut event = create_login_successful_event(create_passport(vec![Arc::new(
        RememberMeBadge::new(PhpArray::new()),
    )]));
    listener.on_successful_login(&mut event).unwrap();

    assert_eq!(0, remember_me_handler.created.lock().unwrap().len());
}

#[test]
fn testCredentialsInvalid() {
    let (remember_me_handler, listener) = setup();

    listener.clear_cookie().unwrap();

    assert_eq!(1, *remember_me_handler.cleared.lock().unwrap());
}
