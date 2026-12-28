//! Port of `Tests/EventListener/RefreshedUserCheckerListenerTest.php`.
//!
//! `assertSame()` of an exception compares its class and message.
//!
//! Upstream: symfony/security-http Tests/EventListener/RefreshedUserCheckerListenerTest.php

use std::sync::{Arc, Mutex};

use php2rs_rustfony_security_http::event::CheckRefreshedUserEvent;
use php2rs_rustfony_security_http::event_listener::RefreshedUserCheckerListener;
use rstest::rstest;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::{
    SwitchUserToken, TokenRef, UsernamePasswordToken,
};
use symfony_security_core::exception::Class;
use symfony_security_core::user::user_checker_interface::UserCheckerInterface;
use symfony_security_core::user::{InMemoryUser, UserRef};

/// `class ThrowingUserChecker`.
#[derive(Default)]
struct ThrowingUserChecker {
    pre_auth_exception: Option<Error>,
    post_auth_exception: Option<Error>,
    pre_auth_calls: Mutex<Vec<String>>,
    post_auth_calls: Mutex<Vec<String>>,
}

impl UserCheckerInterface for ThrowingUserChecker {
    fn check_pre_auth(&self, user: &UserRef) -> Result<(), Error> {
        self.pre_auth_calls
            .lock()
            .unwrap()
            .push(user.get_user_identifier());
        self.pre_auth_exception.clone().map_or(Ok(()), Err)
    }

    fn check_post_auth(&self, user: &UserRef, _: Option<&TokenRef>) -> Result<(), Error> {
        self.post_auth_calls
            .lock()
            .unwrap()
            .push(user.get_user_identifier());
        self.post_auth_exception.clone().map_or(Ok(()), Err)
    }
}

fn user(identifier: &str, password: &str, roles: &[&str]) -> UserRef {
    let roles = roles.iter().map(|role| (*role).to_owned()).collect();
    Arc::new(InMemoryUser::new(Some(identifier), Some(password), roles, true).unwrap())
}

fn create_event() -> CheckRefreshedUserEvent {
    let user = user("foo", "bar", &[]);
    let token = UsernamePasswordToken::new(user.clone(), "main", Vec::new())
        .unwrap()
        .into_ref();

    CheckRefreshedUserEvent::new(token, user.clone(), user, false)
}

/// The listener marks the user as changed, with the checker's exception.
fn assert_marked_as_changed(user_checker: ThrowingUserChecker, class: &str, message: &str) {
    let mut event = create_event();

    RefreshedUserCheckerListener::new(Arc::new(user_checker))
        .invoke(&mut event)
        .unwrap();

    assert!(event.is_user_changed());
    let exception = event.get_exception().unwrap();
    assert!(exception.is_a(class));
    assert_eq!(message, exception.message);
}

#[test]
fn testTheUserIsMarkedAsChangedWhenThePreAuthCheckRejectsTheAccount() {
    assert_marked_as_changed(
        ThrowingUserChecker {
            pre_auth_exception: Some(Error::new(Class::Disabled, "before")),
            ..ThrowingUserChecker::default()
        },
        "DisabledException",
        "before",
    );
}

#[test]
fn testTheUserIsMarkedAsChangedWhenThePostAuthCheckRejectsTheAccount() {
    assert_marked_as_changed(
        ThrowingUserChecker {
            post_auth_exception: Some(Error::new(Class::Disabled, "after")),
            ..ThrowingUserChecker::default()
        },
        "DisabledException",
        "after",
    );
}

#[rstest]
fn testBothChecksRunAndTheVerdictIsLeftAloneWhenTheAccountIsAccepted() {
    let user_checker = Arc::new(ThrowingUserChecker::default());
    let mut event = create_event();

    RefreshedUserCheckerListener::new(user_checker.clone())
        .invoke(&mut event)
        .unwrap();

    assert!(!event.is_user_changed());
    assert_eq!(["foo"], **user_checker.pre_auth_calls.lock().unwrap());
    assert_eq!(["foo"], **user_checker.post_auth_calls.lock().unwrap());
}

#[test]
fn testAnyAuthenticationExceptionMarksTheUserAsChanged() {
    // the firewall treats every AuthenticationException from a checker alike during authentication
    assert_marked_as_changed(
        ThrowingUserChecker {
            pre_auth_exception: Some(Error::new(
                Class::CustomUserMessageAuthentication(Box::default()),
                "Your subscription expired.",
            )),
            ..ThrowingUserChecker::default()
        },
        "CustomUserMessageAuthenticationException",
        "Your subscription expired.",
    );
}

#[test]
fn testOnlyThePostAuthCheckRunsWhenImpersonating() {
    let impersonated = user("user", "pass", &["ROLE_USER"]);
    let impersonator = user("admin", "pass", &["ROLE_ALLOWED_TO_SWITCH"]);
    let original = UsernamePasswordToken::new(impersonator, "main", Vec::new())
        .unwrap()
        .into_ref();
    let token: TokenRef = Arc::new(
        SwitchUserToken::new(
            impersonated.clone(),
            "main",
            impersonated.get_roles(),
            original,
            None,
        )
        .unwrap(),
    );

    let user_checker = Arc::new(ThrowingUserChecker::default());
    let mut event = CheckRefreshedUserEvent::new(token, impersonated.clone(), impersonated, false);

    RefreshedUserCheckerListener::new(user_checker.clone())
        .invoke(&mut event)
        .unwrap();

    assert_eq!(0, user_checker.pre_auth_calls.lock().unwrap().len());
    assert_eq!(["user"], **user_checker.post_auth_calls.lock().unwrap());
}
