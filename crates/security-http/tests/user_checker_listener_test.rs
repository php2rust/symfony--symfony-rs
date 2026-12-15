//! Port of `Tests/EventListener/UserCheckerListenerTest.php`.
//!
//! Upstream: symfony/security-http Tests/EventListener/UserCheckerListenerTest.php

use std::sync::{Arc, Mutex};

use rstest::{fixture, rstest};
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::event::AuthenticationSuccessEvent;
use symfony_security_core::user::user_checker_interface::UserCheckerInterface;
use symfony_security_core::user::{InMemoryUser, UserRef};
use symfony_security_http::authenticator::passport::Passport;
use symfony_security_http::authenticator::passport::badge::{
    BadgeRef, PreAuthenticatedUserBadge, UserBadge,
};
use symfony_security_http::authenticator::token::PostAuthenticationToken;
use symfony_security_http::event::CheckPassportEvent;
use symfony_security_http::event_listener::UserCheckerListener;

use crate::fixtures::DummyAuthenticator;

/// `$this->createMock(UserCheckerInterface::class)`, recording the calls.
#[derive(Default)]
struct MockUserChecker {
    pre_auth: Mutex<Vec<UserRef>>,
    post_auth: Mutex<Vec<(UserRef, Option<TokenRef>)>>,
}

impl UserCheckerInterface for MockUserChecker {
    fn check_pre_auth(&self, user: &UserRef) -> Result<(), Error> {
        self.pre_auth.lock().unwrap().push(user.clone());
        Ok(())
    }

    fn check_post_auth(&self, user: &UserRef, token: Option<&TokenRef>) -> Result<(), Error> {
        self.post_auth
            .lock()
            .unwrap()
            .push((user.clone(), token.cloned()));
        Ok(())
    }
}

/// `setUp()`.
struct Setup {
    user_checker: Arc<MockUserChecker>,
    listener: UserCheckerListener,
    user: UserRef,
}

#[fixture]
fn setup() -> Setup {
    let user_checker = Arc::new(MockUserChecker::default());
    Setup {
        listener: UserCheckerListener::new(user_checker.clone()),
        user_checker,
        user: Arc::new(InMemoryUser::new(Some("test"), None, Vec::new(), true).unwrap()),
    }
}

impl Setup {
    fn user_badge(&self) -> UserBadge {
        let user = self.user.clone();
        UserBadge::with_loader("test", move |_, _| Ok(Some(user.clone()))).unwrap()
    }

    /// `createCheckPassportEvent($passport)`.
    fn create_check_passport_event(&self, passport: Option<Passport>) -> CheckPassportEvent {
        let passport =
            passport.unwrap_or_else(|| Passport::self_validating(self.user_badge(), Vec::new()));

        CheckPassportEvent::new(DummyAuthenticator::shared(), passport)
    }

    fn token(&self) -> TokenRef {
        Arc::new(PostAuthenticationToken::new(self.user.clone(), "main", Vec::new()).unwrap())
    }
}

#[rstest]
fn testPreAuth(setup: Setup) {
    setup
        .listener
        .pre_check_credentials(&mut setup.create_check_passport_event(None))
        .unwrap();

    let calls = setup.user_checker.pre_auth.lock().unwrap();
    assert_eq!(1, calls.len());
    assert!(Arc::ptr_eq(&calls[0], &setup.user));
}

#[rstest]
fn testPreAuthenticatedBadge(setup: Setup) {
    let badge: BadgeRef = Arc::new(PreAuthenticatedUserBadge);
    let passport = Passport::self_validating(setup.user_badge(), vec![badge]);
    setup
        .listener
        .pre_check_credentials(&mut setup.create_check_passport_event(Some(passport)))
        .unwrap();

    assert!(setup.user_checker.pre_auth.lock().unwrap().is_empty());
}

#[rstest]
fn testPostAuthValidCredentials(setup: Setup) {
    setup
        .listener
        .post_check_credentials(&AuthenticationSuccessEvent::new(setup.token()))
        .unwrap();

    let calls = setup.user_checker.post_auth.lock().unwrap();
    assert_eq!(1, calls.len());
    assert!(Arc::ptr_eq(&calls[0].0, &setup.user));
}

#[rstest]
fn testTokenIsPassedToPost(setup: Setup) {
    let token = setup.token();
    setup
        .listener
        .post_check_credentials(&AuthenticationSuccessEvent::new(token.clone()))
        .unwrap();

    let calls = setup.user_checker.post_auth.lock().unwrap();
    assert_eq!(1, calls.len());
    assert!(Arc::ptr_eq(&calls[0].0, &setup.user));
    assert!(Arc::ptr_eq(calls[0].1.as_ref().unwrap(), &token));
}
