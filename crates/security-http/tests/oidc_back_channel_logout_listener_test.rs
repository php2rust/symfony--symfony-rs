//! `Tests\EventListener\OidcBackChannelLogoutListenerTest`.
//!
//! Upstream: symfony/security-http Tests/EventListener/OidcBackChannelLogoutListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_security_http::event::CheckRefreshedUserEvent;
use php2rs_rustfony_security_http::event_listener::OidcBackChannelLogoutListener;
use php2rs_rustfony_security_http::exception::OIDC_SESSION_ENDED_EXCEPTION;
use php2rs_rustfony_security_http::oidc::OidcEndedSessions;
use psr_cache::CacheItemPoolInterface;
use rstest::rstest;
use symfony_cache::ArrayAdapter;
use symfony_security_core::authentication::token::{TokenRef, UsernamePasswordToken};
use symfony_security_core::user::{InMemoryUser, UserRef};

use crate::oidc_support::StubPool;

fn bob() -> UserRef {
    Arc::new(InMemoryUser::new(Some("bob"), None, Vec::new(), true).unwrap())
}

fn token_without_sid() -> TokenRef {
    UsernamePasswordToken::new(bob(), "main", Vec::new())
        .unwrap()
        .into_ref()
}

fn create_token(sid: Value, firewall_name: &str) -> TokenRef {
    let token = UsernamePasswordToken::new(bob(), firewall_name, Vec::new())
        .unwrap()
        .into_ref();
    token.set_attribute("oidc_sid", sid).unwrap();
    token
}

fn session_42() -> TokenRef {
    create_token(Value::from("session-42"), "main")
}

/// The event after the listener of the `main` firewall.
fn listen(
    ended_sessions: OidcEndedSessions,
    token: TokenRef,
    user_changed: bool,
) -> CheckRefreshedUserEvent {
    let mut event = CheckRefreshedUserEvent::new(token, bob(), bob(), user_changed);
    OidcBackChannelLogoutListener::new(Arc::new(ended_sessions), "main")
        .invoke(&mut event)
        .unwrap();
    event
}

fn ended_sessions(cache: impl CacheItemPoolInterface + 'static) -> OidcEndedSessions {
    OidcEndedSessions::new(cache, "main", 86400)
}

/// The sessions of a provider that ended `$sid`.
fn ended(sid: &str) -> OidcEndedSessions {
    let sessions = ended_sessions(ArrayAdapter::default());
    sessions.record(sid).unwrap();
    sessions
}

/// An application tells this deauthentication from any other by its class.
#[rstest]
fn testATokenWhoseProviderSessionEndedIsDeauthenticated() {
    let event = listen(ended("session-42"), session_42(), false);

    assert!(event.is_user_changed());
    let exception = event.get_exception().unwrap();
    assert!(
        exception.is_a(OIDC_SESSION_ENDED_EXCEPTION),
        "{exception:?}"
    );
    assert_eq!(
        "The OIDC provider ended the session this login belongs to.",
        exception.message_key()
    );
}

#[rstest]
fn testATokenWhoseProviderSessionIsStillOpenIsLeftAlone() {
    let event = listen(ended("session-43"), session_42(), false);

    assert!(!event.is_user_changed());
    assert!(event.get_exception().is_none());
}

#[rstest]
fn testATokenNamingNoProviderSessionCostsNoLookup() {
    let tokens = [
        ("no attribute at all", token_without_sid()),
        (
            "a provider issuing no \"sid\"",
            create_token(Value::Null, "main"),
        ),
        ("an empty \"sid\"", create_token(Value::from(""), "main")),
    ];

    for (case, token) in tokens {
        let cache = StubPool::new(true);

        let event = listen(ended_sessions(cache.clone()), token, false);

        assert!(!event.is_user_changed(), "{case}");
        assert_eq!(0, cache.lookups(), "{case}");
    }
}

/// The listener runs on every firewall, so the one of a firewall only answers
/// for its own.
///
/// Two providers are free to mint the same opaque "sid", which without this
/// would have the logout of one end the logins of the other.
#[rstest]
fn testATokenMintedOnAnotherFirewallIsLeftAloneAndCostsNoLookup() {
    let cache = StubPool::new(true);
    let token = create_token(Value::from("session-42"), "admin");

    let event = listen(ended_sessions(cache.clone()), token, false);

    assert!(!event.is_user_changed());
    assert!(event.get_exception().is_none());
    assert_eq!(0, cache.lookups());
}

/// The very same sid, on the firewall that recorded its end.
#[rstest]
fn testTheSameSessionEndedOnItsOwnFirewallIsRefused() {
    assert!(listen(ended("session-42"), session_42(), false).is_user_changed());
}

#[rstest]
fn testAVerdictThisListenerDoesNotShareIsLeftUntouched() {
    let sessions = ended_sessions(ArrayAdapter::default());

    assert!(listen(sessions, session_42(), true).is_user_changed());
}
