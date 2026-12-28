//! `Tests\EventListener\AuthenticationProofsListenerTest`.
//!
//! Upstream: symfony/security-http Tests/EventListener/AuthenticationProofsListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::serialize::{Classes, serialize};
use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_security_http::authentication::AuthenticatorInterface;
use php2rs_rustfony_security_http::authenticator::passport::Passport;
use php2rs_rustfony_security_http::authenticator::passport::badge::{
    AuthenticationMethodBadge, BadgeInterface, UserBadge,
};
use php2rs_rustfony_security_http::event::LoginSuccessEvent;
use php2rs_rustfony_security_http::event_listener::AuthenticationProofsListener;
use rstest::rstest;
use symfony_event_dispatcher::Subscription;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::authentication::authentication_method::{
    ONE_TIME_PASSWORD, PASSWORD, UNSPECIFIED,
};
use symfony_security_core::authentication::token::token_interface::token_value;
use symfony_security_core::authentication::token::{
    RememberMeToken, TokenRef, UsernamePasswordToken,
};
use symfony_security_core::user::{InMemoryUser, UserRef};

use crate::common::{collect_deprecations, request};
use crate::fixtures::NullUserToken;
use crate::oidc_support::{mock_clock, timestamp};

/// `$this->createStub(InteractiveAuthenticatorInterface::class)`, or an
/// `AuthenticatorInterface` that is not interactive.
struct StubAuthenticator {
    interactive: bool,
}

impl AuthenticatorInterface for StubAuthenticator {
    fn class(&self) -> &'static str {
        "StubAuthenticator"
    }

    fn supports(&self, _: &RequestHandle) -> Result<Option<bool>, Throwable> {
        Ok(None)
    }

    fn authenticate(&self, _: &RequestHandle) -> Result<Passport, Throwable> {
        unreachable!("the stub does not authenticate")
    }

    fn create_token(&self, _: &mut Passport, _: &str) -> Result<TokenRef, Throwable> {
        unreachable!("the stub creates no token")
    }

    fn on_authentication_success(
        &self,
        _: &RequestHandle,
        _: &TokenRef,
        _: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        Ok(None)
    }

    fn on_authentication_failure(
        &self,
        _: &RequestHandle,
        _: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        Ok(None)
    }

    fn is_interactive(&self) -> bool {
        self.interactive
    }
}

fn user(identifier: &str) -> UserRef {
    Arc::new(
        InMemoryUser::new(
            Some(identifier),
            Some("password"),
            vec!["ROLE_USER".to_owned()],
            true,
        )
        .unwrap(),
    )
}

fn token_of(identifier: &str) -> TokenRef {
    UsernamePasswordToken::new(user(identifier), "main", vec!["ROLE_USER".to_owned()])
        .unwrap()
        .into_ref()
}

fn create_token() -> TokenRef {
    token_of("wouter")
}

/// The arguments of `createLoginSuccessEvent()`, after the token.
struct Login {
    previous_token: Option<TokenRef>,
    interactive: bool,
    methods: Vec<&'static str>,
}

impl Default for Login {
    fn default() -> Self {
        Self {
            previous_token: None,
            interactive: true,
            methods: Vec::new(),
        }
    }
}

/// The proofs of `$token` after the login that the listener is told of.
fn on_login_success(now: Option<&str>, token: &TokenRef, login: Login) -> PhpArray {
    let mut badges: Vec<Arc<dyn BadgeInterface>> = Vec::new();
    if !login.methods.is_empty() {
        badges.push(Arc::new(
            AuthenticationMethodBadge::new(login.methods).unwrap(),
        ));
    }
    let user_badge = UserBadge::new("wouter", None, None, None).unwrap();
    let mut event = LoginSuccessEvent::new(
        Arc::new(StubAuthenticator {
            interactive: login.interactive,
        }),
        Passport::self_validating(user_badge, badges),
        token.clone(),
        request(),
        None,
        "main",
        login.previous_token,
    );

    AuthenticationProofsListener::new(now.and_then(mock_clock))
        .on_login_success(&mut event)
        .unwrap();

    proofs(token)
}

fn proofs(token: &TokenRef) -> PhpArray {
    token.get_authentication_proofs().unwrap()
}

fn set_proofs(token: &TokenRef, proofs: PhpArray) {
    token.set_authentication_proofs(proofs).unwrap().unwrap();
}

#[rstest]
fn testAnInteractiveLoginIsRecordedAtTheClockTime() {
    let now = "2026-09-11 12:00:00";

    assert_eq!(
        php_array![UNSPECIFIED => timestamp(now)],
        on_login_success(Some(now), &create_token(), Login::default())
    );
}

#[rstest]
fn testItFallsBackToTheSystemTimeWithoutAClock() {
    let _clock = php2rs_compatibility_tools::value::clock::mock(1_234_567_890);

    assert_eq!(
        php_array![UNSPECIFIED => 1_234_567_890],
        on_login_success(None, &create_token(), Login::default())
    );
}

#[rstest]
fn testTheMethodsTheAuthenticatorStatesAreRecorded() {
    let now = "2026-09-11 12:00:00";

    assert_eq!(
        php_array![
            PASSWORD => timestamp(now),
            ONE_TIME_PASSWORD => timestamp(now),
        ],
        on_login_success(
            Some(now),
            &create_token(),
            Login {
                methods: vec![PASSWORD, ONE_TIME_PASSWORD],
                ..Login::default()
            }
        )
    );
}

/// The second step of a 2FA flow authenticates the token of the first step
/// again, so its proof has to be added to the first factor rather than
/// skipped over it.
#[rstest]
fn testTheMethodsOfTheBadgeAreAddedToTheProofsTheTokenAlreadyHolds() {
    let token = create_token();
    set_proofs(&token, php_array![PASSWORD => 100]);

    assert_eq!(
        php_array![ONE_TIME_PASSWORD => 200, PASSWORD => 100],
        on_login_success(
            Some("@200"),
            &token,
            Login {
                methods: vec![ONE_TIME_PASSWORD],
                ..Login::default()
            }
        )
    );
}

#[rstest]
fn testANonInteractiveLoginRecordsNothing() {
    assert_eq!(
        PhpArray::new(),
        on_login_success(
            None,
            &create_token(),
            Login {
                interactive: false,
                methods: vec![PASSWORD],
                ..Login::default()
            }
        )
    );
}

/// The authenticator is interactive, but presenting a cookie proves nothing
/// about the credentials, and the entry would outlive the token through the
/// carry-over.
#[rstest]
fn testARememberMeLoginIsNotAProof() {
    let token = RememberMeToken::new(user("wouter"), "main")
        .unwrap()
        .into_ref();

    assert_eq!(
        PhpArray::new(),
        on_login_success(None, &token, Login::default())
    );
}

#[rstest]
fn testTheRecordedTimeSurvivesSerialization() {
    let token = create_token();
    let recorded = on_login_success(None, &token, Login::default());

    let data = serialize(&token_value(&token));
    let value = symfony_security_core::php::unserialize(data.as_bytes(), &Classes::default())
        .unwrap()
        .unwrap();
    let unserialized = symfony_security_core::php::unserialized_token(&value).unwrap();

    assert_ne!(PhpArray::new(), recorded);
    assert_eq!(recorded, proofs(&unserialized));
}

/// `AuthenticatorManager` calls `createToken()` before it dispatches the
/// event, so an authenticator that knows which methods were proven and when,
/// such as an OIDC client reading the "amr" and `auth_time` claims, would
/// otherwise be lost.
#[rstest]
fn testItDoesNotOverwriteWhatTheAuthenticatorAlreadyRecorded() {
    let token = create_token();
    set_proofs(&token, php_array![ONE_TIME_PASSWORD => 1_234_567_890]);

    assert_eq!(
        php_array![ONE_TIME_PASSWORD => 1_234_567_890],
        on_login_success(Some("2026-09-11 12:00:00"), &token, Login::default())
    );
}

/// A re-authentication replaces the token, and a second factor proven at
/// login must not be lost with it; the newer entry wins where both tokens
/// have one.
#[rstest]
fn testTheProofsOfThePreviousTokenOfTheSameUserAreCarriedOver() {
    let previous_token = create_token();
    set_proofs(
        &previous_token,
        php_array![ONE_TIME_PASSWORD => 100, UNSPECIFIED => 100],
    );

    assert_eq!(
        php_array![UNSPECIFIED => 200, ONE_TIME_PASSWORD => 100],
        on_login_success(
            Some("@200"),
            &create_token(),
            Login {
                previous_token: Some(previous_token),
                ..Login::default()
            }
        )
    );
}

#[rstest]
fn testANonInteractiveLoginOfTheSameUserInheritsTheProofs() {
    let previous_token = create_token();
    set_proofs(&previous_token, php_array![ONE_TIME_PASSWORD => 100]);

    assert_eq!(
        php_array![ONE_TIME_PASSWORD => 100],
        on_login_success(
            None,
            &create_token(),
            Login {
                previous_token: Some(previous_token),
                interactive: false,
                ..Login::default()
            }
        )
    );
}

#[rstest]
fn testTheProofsOfAnotherUserAreNotCarriedOver() {
    let previous_token = token_of("someone-else");
    set_proofs(&previous_token, php_array![ONE_TIME_PASSWORD => 100]);

    assert_eq!(
        php_array![UNSPECIFIED => 200],
        on_login_success(
            Some("@200"),
            &create_token(),
            Login {
                previous_token: Some(previous_token),
                ..Login::default()
            }
        )
    );
}

#[rstest]
fn testNothingIsCarriedOverWithoutAPreviousTokenOrWithoutProofsOnIt() {
    for previous_token in [None, Some(create_token())] {
        assert_eq!(
            PhpArray::new(),
            on_login_success(
                None,
                &create_token(),
                Login {
                    previous_token,
                    interactive: false,
                    ..Login::default()
                }
            )
        );
    }
}

/// The token stands for one whose class does not have the methods.
#[rstest]
fn testATokenWithoutTheProofsMethodsIsDeprecatedAndLeftAlone() {
    let token = NullUserToken::new_ref();
    assert!(token.get_authentication_proofs().is_none());

    let user_badge = UserBadge::new("wouter", None, None, None).unwrap();
    let mut event = LoginSuccessEvent::new(
        Arc::new(StubAuthenticator { interactive: true }),
        Passport::self_validating(user_badge, Vec::new()),
        token.clone(),
        request(),
        None,
        "main",
        None,
    );
    let (result, deprecations) = collect_deprecations(|| {
        AuthenticationProofsListener::new(None).on_login_success(&mut event)
    });

    result.unwrap();
    assert_eq!(
        vec![format!(
            "Since symfony/security-http 8.2: Not implementing \"{}::setAuthenticationProofs()\" is deprecated, the method will be added to \"Symfony\\Component\\Security\\Core\\Authentication\\Token\\TokenInterface\" in 9.0; no authentication proof is recorded until then.",
            token.class()
        )],
        deprecations
    );
}

#[rstest]
fn testItSubscribesToLoginSuccess() {
    assert_eq!(
        vec![(
            LoginSuccessEvent::CLASS,
            Subscription::Prioritized("onLoginSuccess", 256)
        )],
        AuthenticationProofsListener::get_subscribed_events()
    );
}
