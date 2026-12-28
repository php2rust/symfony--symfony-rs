//! Port of the upstream tests `Tests/Authentication/RememberMe/*Test.php`:
//! `CacheTokenVerifierTest`, `InMemoryTokenProviderTest` and
//! `PersistentTokenTest`.
//!
//! Upstream: symfony/security-core Tests/Authentication/RememberMe/CacheTokenVerifierTest.php Tests/Authentication/RememberMe/InMemoryTokenProviderTest.php Tests/Authentication/RememberMe/PersistentTokenTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, date_default_timezone_get};
use php2rs_rustfony_security_core::authentication::remember_me::{
    CacheTokenVerifier, InMemoryTokenProvider, PersistentToken, PersistentTokenInterface,
    PersistentTokenRef, TokenProviderInterface, TokenVerifierInterface,
};
use rstest::{fixture, rstest};
use symfony_cache::array_adapter::ArrayAdapter;

const TOKEN_NOT_FOUND: &str =
    "Symfony\\Component\\Security\\Core\\Exception\\TokenNotFoundException";

/// `new \DateTimeImmutable()`.
#[fixture]
fn now() -> DateTimeImmutable {
    DateTimeImmutable::now(date_default_timezone_get())
}

fn token(user: &str, series: &str, value: &str, last_used: &DateTimeImmutable) -> PersistentToken {
    PersistentToken::new(user, series, value, last_used).unwrap()
}

// CacheTokenVerifierTest

#[rstest]
fn testVerifyCurrentToken(now: DateTimeImmutable) {
    let verifier = CacheTokenVerifier::new(ArrayAdapter::new());
    let token = token("user", "series1@special:chars=/", "value", &now);
    assert!(verifier.verify_token(&token, "value").unwrap());
}

#[rstest]
fn testVerifyFailsInvalidToken(now: DateTimeImmutable) {
    let verifier = CacheTokenVerifier::new(ArrayAdapter::new());
    let token = token("user", "series1@special:chars=/", "value", &now);
    assert!(!verifier.verify_token(&token, "wrong-value").unwrap());
}

#[rstest]
fn testVerifyOutdatedToken(now: DateTimeImmutable) {
    let verifier = CacheTokenVerifier::new(ArrayAdapter::new());
    let outdated_token = token("user", "series1@special:chars=/", "value", &now);
    let new_token = token("user", "series1@special:chars=/", "newvalue", &now);
    verifier
        .update_existing_token(&outdated_token, "newvalue", &now)
        .unwrap();
    assert!(verifier.verify_token(&new_token, "value").unwrap());
}

// InMemoryTokenProviderTest

#[rstest]
fn testCreateNewToken(now: DateTimeImmutable) {
    let provider = InMemoryTokenProvider::new();

    let token: PersistentTokenRef = Arc::new(token("foo", "foo", "foo", &now));
    provider.create_new_token(Arc::clone(&token)).unwrap();

    assert!(Arc::ptr_eq(
        &provider.load_token_by_series("foo").unwrap(),
        &token
    ));
}

#[test]
fn testLoadTokenBySeriesThrowsNotFoundException() {
    let e = InMemoryTokenProvider::new()
        .load_token_by_series("foo")
        .unwrap_err();
    assert!(e.is_a(TOKEN_NOT_FOUND));
}

#[rstest]
fn testUpdateToken(now: DateTimeImmutable) {
    let provider = InMemoryTokenProvider::new();

    provider
        .create_new_token(Arc::new(token("foo", "foo", "foo", &now)))
        .unwrap();
    // `$lastUsed = new \DateTime()`
    let last_used = DateTimeImmutable::now(date_default_timezone_get());
    provider.update_token("foo", "newFoo", &last_used).unwrap();
    let token = provider.load_token_by_series("foo").unwrap();

    assert_eq!("newFoo", token.get_token_value());
    assert_eq!(token.get_last_used(), last_used);
}

#[rstest]
fn testDeleteToken(now: DateTimeImmutable) {
    let provider = InMemoryTokenProvider::new();

    provider
        .create_new_token(Arc::new(token("foo", "foo", "foo", &now)))
        .unwrap();
    provider.delete_token_by_series("foo").unwrap();

    let e = provider.load_token_by_series("foo").unwrap_err();
    assert!(e.is_a(TOKEN_NOT_FOUND));
}

// PersistentTokenTest

#[rstest]
fn testConstructor(now: DateTimeImmutable) {
    let token = token("fooname", "fooseries", "footokenvalue", &now);

    assert_eq!("fooname", token.get_user_identifier());
    assert_eq!("fooseries", token.get_series());
    assert_eq!("footokenvalue", token.get_token_value());
    assert_eq!(now, token.get_last_used());
}

/// A `\DateTime` given: the token keeps its instant (the Rust API takes
/// the immutable copy `DateTimeImmutable::createFromInterface()` makes).
#[rstest]
fn testDateTime(now: DateTimeImmutable) {
    let last_used = php2rs_compatibility_tools::value::datetime::DateTime::new(now);
    let token = token("fooname", "fooseries", "footokenvalue", &last_used.get());

    assert_eq!(last_used.get(), token.get_last_used());
}
