//! `Tests\Oidc\OidcEndedSessionsTest`.
//!
//! Upstream: symfony/security-http Tests/Oidc/OidcEndedSessionsTest.php

use std::sync::Arc;

use php2rs_rustfony_security_http::oidc::OidcEndedSessions;
use psr_cache::Ttl;
use rstest::rstest;
use symfony_cache::ArrayAdapter;

use crate::login_link_handler_test::SharedPool;
use crate::oidc_support::StubPool;

fn ended_sessions(cache: &Arc<ArrayAdapter>, namespace: &str) -> OidcEndedSessions {
    OidcEndedSessions::new(SharedPool(Arc::clone(cache)), namespace, 86400)
}

#[rstest]
fn testASessionIsOnlyEndedOnceItHasBeenRecorded() {
    let sessions = ended_sessions(&Arc::default(), "main");

    assert!(!sessions.has("session-42").unwrap());

    sessions.record("session-42").unwrap();

    assert!(sessions.has("session-42").unwrap());
    assert!(!sessions.has("session-43").unwrap());
}

#[rstest]
fn testRecordingTheSameEndTwiceSaysWhatItAlreadySaid() {
    let sessions = ended_sessions(&Arc::default(), "main");

    sessions.record("session-42").unwrap();
    sessions.record("session-42").unwrap();

    assert!(sessions.has("session-42").unwrap());
}

#[rstest]
fn testTwoFirewallsDoNotReadEachOthersEntries() {
    let cache = Arc::default();

    ended_sessions(&cache, "main").record("session-42").unwrap();

    assert!(!ended_sessions(&cache, "admin").has("session-42").unwrap());
}

#[rstest]
fn testAnEntryIsKeptForTheLifetimeItWasGiven() {
    let cache = StubPool::new(true);

    OidcEndedSessions::new(cache.clone(), "main", 5040)
        .record("session-42")
        .unwrap();

    assert_eq!(vec![Some(Ttl::Seconds(5040))], cache.expirations());
}

#[rstest]
fn testASidIsNeverHandedToTheCacheBackendAsItIs() {
    let cache = Arc::default();
    let sid = "a sid {with} reserved/characters";

    ended_sessions(&cache, "main").record(sid).unwrap();

    assert!(ended_sessions(&cache, "main").has(sid).unwrap());
    let keys: Vec<String> = cache
        .get_values(false)
        .into_iter()
        .map(|(key, _)| String::from_utf8_lossy(&key).into_owned())
        .collect();
    assert_eq!(1, keys.len());
    assert!(!keys[0].contains("reserved/characters"), "{keys:?}");
}
