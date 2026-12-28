//! Port of `Tests/EventListener/SessionStrategyListenerTest.php`.
//!
//! Upstream: symfony/security-http Tests/EventListener/SessionStrategyListenerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_security_http::authenticator::passport::Passport;
use php2rs_rustfony_security_http::authenticator::passport::badge::UserBadge;
use php2rs_rustfony_security_http::event::LoginSuccessEvent;
use php2rs_rustfony_security_http::event_listener::SessionStrategyListener;
use php2rs_rustfony_security_http::session::SessionAuthenticationStrategyInterface;
use rstest::{fixture, rstest};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::authentication::token::{
    NullToken, PreAuthenticatedToken, TokenRef, UsernamePasswordToken,
};
use symfony_security_core::user::{InMemoryUser, UserRef};

use crate::common::request;
use crate::fixtures::DummyAuthenticator;

/// `$this->createMock(SessionAuthenticationStrategyInterface::class)`,
/// recording `onAuthentication()` calls.
#[derive(Default)]
struct MockStrategy {
    calls: Mutex<Vec<(RequestHandle, TokenRef)>>,
}

impl SessionAuthenticationStrategyInterface for MockStrategy {
    fn on_authentication(
        &self,
        request: &RequestHandle,
        token: &TokenRef,
    ) -> Result<(), Throwable> {
        self.calls
            .lock()
            .unwrap()
            .push((request.clone(), token.clone()));
        Ok(())
    }
}

/// `setUp()`.
struct Setup {
    session_authentication_strategy: Arc<MockStrategy>,
    listener: SessionStrategyListener,
    request: RequestHandle,
    token: TokenRef,
}

#[fixture]
fn setup() -> Setup {
    let session_authentication_strategy = Arc::new(MockStrategy::default());
    Setup {
        listener: SessionStrategyListener::new(session_authentication_strategy.clone()),
        session_authentication_strategy,
        request: request(),
        token: NullToken::new_ref(),
    }
}

fn user(name: &str) -> UserRef {
    Arc::new(InMemoryUser::new(Some(name), Some("password"), Vec::new(), true).unwrap())
}

fn no_user_badge() -> UserBadge {
    UserBadge::with_loader("test", |_, _| Ok(None)).unwrap()
}

impl Setup {
    /// `createEvent($firewallName)`.
    fn create_event(&self, firewall_name: &str) -> LoginSuccessEvent {
        LoginSuccessEvent::new(
            DummyAuthenticator::shared(),
            Passport::self_validating(
                UserBadge::with_loader("test", |username, _| {
                    Ok(Some(
                        Arc::new(InMemoryUser::new(Some(username), None, Vec::new(), true)?)
                            as UserRef,
                    ))
                })
                .unwrap(),
                Vec::new(),
            ),
            self.token.clone(),
            self.request.clone(),
            None,
            firewall_name,
            None,
        )
    }

    /// `configurePreviousSession()`.
    fn configure_previous_session(&self) {
        use symfony_http_foundation::session::Session;
        use symfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;
        let session_storage = Arc::new(MockArraySessionStorage::new("test_session_name", None));
        let session = Arc::new(Session::new(session_storage, None, None, None).unwrap());
        self.request.with_mut(|r| {
            r.set_session(session);
            r.cookies_mut()
                .set("test_session_name", Value::from("session_cookie_val"))
                .unwrap();
        });
    }

    fn calls(&self) -> Vec<(RequestHandle, TokenRef)> {
        self.session_authentication_strategy
            .calls
            .lock()
            .unwrap()
            .clone()
    }
}

#[rstest]
fn testRequestWithSession(setup: Setup) {
    setup.configure_previous_session();

    setup
        .listener
        .on_successful_login(&setup.create_event("main_firewall"))
        .unwrap();

    let calls = setup.calls();
    assert_eq!(1, calls.len());
    assert!(calls[0].0.same(&setup.request));
    assert!(Arc::ptr_eq(&calls[0].1, &setup.token));
}

#[rstest]
fn testRequestWithoutPreviousSession(setup: Setup) {
    setup
        .listener
        .on_successful_login(&setup.create_event("main_firewall"))
        .unwrap();

    assert!(setup.calls().is_empty());
}

#[rstest]
fn testStatelessFirewalls(setup: Setup) {
    // upstream passes a second argument, ['api_firewall'], which the
    // constructor does not take
    let listener = SessionStrategyListener::new(setup.session_authentication_strategy.clone());
    listener
        .on_successful_login(&setup.create_event("api_firewall"))
        .unwrap();

    assert!(setup.calls().is_empty());
}

#[rstest]
fn testRequestWithSamePreviousUser(setup: Setup) {
    setup.configure_previous_session();

    let token: TokenRef =
        Arc::new(UsernamePasswordToken::new(user("test"), "main", Vec::new()).unwrap());
    let previous_token: TokenRef =
        Arc::new(UsernamePasswordToken::new(user("test"), "main", Vec::new()).unwrap());

    let event = LoginSuccessEvent::new(
        DummyAuthenticator::shared(),
        Passport::self_validating(no_user_badge(), Vec::new()),
        token,
        setup.request.clone(),
        None,
        "main_firewall",
        Some(previous_token),
    );

    setup.listener.on_successful_login(&event).unwrap();
    assert!(setup.calls().is_empty());
}

#[rstest]
fn testRequestWithSamePreviousUserButDifferentTokenType(setup: Setup) {
    setup.configure_previous_session();

    let token: TokenRef =
        Arc::new(PreAuthenticatedToken::new(user("test"), "main", Vec::new()).unwrap());
    let previous_token: TokenRef =
        Arc::new(UsernamePasswordToken::new(user("test"), "main", Vec::new()).unwrap());

    let event = LoginSuccessEvent::new(
        DummyAuthenticator::shared(),
        Passport::self_validating(no_user_badge(), Vec::new()),
        token.clone(),
        setup.request.clone(),
        None,
        "main_firewall",
        Some(previous_token),
    );

    setup.listener.on_successful_login(&event).unwrap();
    let calls = setup.calls();
    assert_eq!(1, calls.len());
    assert!(calls[0].0.same(&setup.request));
    assert!(Arc::ptr_eq(&calls[0].1, &token));
}
