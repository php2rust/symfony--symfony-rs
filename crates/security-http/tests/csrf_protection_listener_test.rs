//! Port of `Tests/EventListener/CsrfProtectionListenerTest.php`.
//!
//! Upstream: symfony/security-http Tests/EventListener/CsrfProtectionListenerTest.php

use std::sync::Arc;

use php2rs_rustfony_security_http::authenticator::passport::Passport;
use php2rs_rustfony_security_http::authenticator::passport::badge::{
    BadgeInterface, CsrfTokenBadge, UserBadge,
};
use php2rs_rustfony_security_http::event::CheckPassportEvent;
use php2rs_rustfony_security_http::event_listener::CsrfProtectionListener;
use symfony_security_core::user::{InMemoryUser, UserRef};
use symfony_security_csrf::CsrfToken;

use crate::common::MockCsrfTokenManager;
use crate::fixtures::DummyAuthenticator;

/// `createEvent($passport)`.
fn create_event(passport: Passport) -> CheckPassportEvent {
    CheckPassportEvent::new(DummyAuthenticator::shared(), passport)
}

/// `createPassport($badge)`.
fn create_passport(badge: Option<Arc<CsrfTokenBadge>>) -> Passport {
    let mut passport = Passport::self_validating(
        UserBadge::with_loader("wouter", |username, _| {
            Ok(Some(Arc::new(InMemoryUser::new(
                Some(username),
                Some("pass"),
                Vec::new(),
                true,
            )?) as UserRef))
        })
        .unwrap(),
        Vec::new(),
    );
    if let Some(badge) = badge {
        passport.add_badge(badge, None);
    }

    passport
}

#[test]
fn testNoCsrfTokenBadge() {
    let csrf_token_manager = MockCsrfTokenManager::returning(true);

    let mut event = create_event(create_passport(None));
    let listener = CsrfProtectionListener::new(csrf_token_manager.clone());
    listener.check_passport(&mut event).unwrap();

    assert!(csrf_token_manager.checked.lock().unwrap().is_empty());
}

#[test]
fn testValidCsrfToken() {
    let csrf_token_manager = MockCsrfTokenManager::returning(true);

    let badge = Arc::new(CsrfTokenBadge::new(
        "authenticator_token_id",
        Some("abc123".to_owned()),
    ));
    let mut event = create_event(create_passport(Some(badge.clone())));
    let listener = CsrfProtectionListener::new(csrf_token_manager.clone());
    listener.check_passport(&mut event).unwrap();

    assert_eq!(
        vec![CsrfToken::new("authenticator_token_id", Some("abc123"))],
        *csrf_token_manager.checked.lock().unwrap()
    );
    assert!(badge.is_resolved());
}

#[test]
fn testInvalidCsrfToken() {
    let csrf_token_manager = MockCsrfTokenManager::returning(false);

    let mut event = create_event(create_passport(Some(Arc::new(CsrfTokenBadge::new(
        "authenticator_token_id",
        Some("abc123".to_owned()),
    )))));

    let listener = CsrfProtectionListener::new(csrf_token_manager.clone());

    let e = listener.check_passport(&mut event).unwrap_err();
    assert!(e.is_a("InvalidCsrfTokenException"));
    assert_eq!("Invalid CSRF token.", e.message);
    assert_eq!(1, csrf_token_manager.checked.lock().unwrap().len());
}
