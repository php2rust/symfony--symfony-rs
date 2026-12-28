//! Port of the tests that Symfony 8.2 added to
//! `Tests/Authorization/Voter/AuthenticatedVoterTest.php`; the others are
//! in `voter_test.rs`.
//!
//! Upstream: symfony/security-core Tests/Authorization/Voter/AuthenticatedVoterTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_security_core::authentication::authentication_method::{PASSWORD, UNSPECIFIED};
use php2rs_rustfony_security_core::authentication::token::TokenRef;
use php2rs_rustfony_security_core::authentication::{
    AuthenticationTrustResolver, AuthenticationTrustResolverInterface,
};
use php2rs_rustfony_security_core::authorization::voter::AuthenticatedVoter;
use php2rs_rustfony_security_core::authorization::voter::authenticated_voter::{
    IS_AUTHENTICATED_FULLY, IS_AUTHENTICATED_RECENTLY, IS_AUTHENTICATED_REMEMBERED,
    IS_AUTHENTICATED_VERY_RECENTLY, IS_IMPERSONATOR,
};
use php2rs_rustfony_security_core::authorization::voter::voter_interface::{
    ACCESS_DENIED, ACCESS_GRANTED, Vote, VoterInterface,
};
use rstest::rstest;
use symfony_clock::MockClock;
use symfony_deprecation_contracts::collect;

use crate::authentication_trust_resolver_test::FakeCustomToken;
use crate::common::proofs;
use crate::mocks::CustomTrustResolver;
use crate::voter_test::get_token;

fn time() -> i64 {
    php2rs_compatibility_tools::value::clock::time()
}

fn voter(resolver: impl AuthenticationTrustResolverInterface + 'static) -> AuthenticatedVoter {
    AuthenticatedVoter::new(Box::new(resolver))
}

/// `new AuthenticationTrustResolver($recent, $veryRecent)`.
fn resolver(recent: i64, very_recent: i64) -> AuthenticationTrustResolver {
    AuthenticationTrustResolver::new(recent, very_recent, None)
}

/// `$this->getToken($authenticated)` with one unspecified proof.
fn proven(authenticated: &str, time: i64) -> TokenRef {
    let token = get_token(authenticated);
    proofs(&token, &[(UNSPECIFIED, time)]);
    token
}

/// `$voter->vote($token, null, $attributes, $vote = new Vote())`.
fn vote(voter: &AuthenticatedVoter, token: &TokenRef, attributes: &[&str]) -> (i32, Vote) {
    let attributes: Vec<Value> = attributes.iter().map(|a| Value::from(*a)).collect();
    let mut vote = Vote::default();
    let result = voter
        .vote(token, &Value::Null, &attributes, Some(&mut vote))
        .unwrap();
    (result, vote)
}

/// `$voter->vote($token, null, [$attribute])`.
fn result(voter: &AuthenticatedVoter, token: &TokenRef, attribute: &str) -> i32 {
    voter
        .vote(token, &Value::Null, &[Value::from(attribute)], None)
        .unwrap()
}

#[test]
fn testRecentlyAuthenticatedIsGrantedWithinTheLifetime() {
    let token = proven("fully", time() - 60);

    let voter = voter(resolver(900, 300));

    assert_eq!(
        ACCESS_GRANTED,
        result(&voter, &token, IS_AUTHENTICATED_RECENTLY)
    );
}

#[test]
fn testRecentlyAuthenticatedIsDeniedOnceTheLifetimeElapsed() {
    let token = proven("fully", time() - 901);

    let voter = voter(resolver(900, 300));

    assert_eq!(
        ACCESS_DENIED,
        result(&voter, &token, IS_AUTHENTICATED_RECENTLY)
    );
}

#[test]
fn testFullyAuthenticatedDoesNotImplyRecentlyAuthenticated() {
    let voter = voter(resolver(900, 300));

    assert_eq!(
        ACCESS_GRANTED,
        result(&voter, &get_token("fully"), IS_AUTHENTICATED_FULLY)
    );
    assert_eq!(
        ACCESS_DENIED,
        result(&voter, &get_token("fully"), IS_AUTHENTICATED_RECENTLY)
    );
}

#[test]
fn testRecentlyAuthenticatedIsDeniedForARememberedToken() {
    let token = proven("remembered", time());

    let voter = voter(resolver(900, 300));

    assert_eq!(
        ACCESS_DENIED,
        result(&voter, &token, IS_AUTHENTICATED_RECENTLY)
    );
}

#[test]
fn testRecentlyAuthenticatedUsesTheInjectedClock() {
    let clock = Arc::new(MockClock::new("2026-09-11 12:00:00", None).unwrap());
    let token = proven("fully", clock.now().get_timestamp());

    let voter = voter(AuthenticationTrustResolver::new(
        900,
        300,
        Some(clock.clone()),
    ));

    for (sleep, expected) in [
        (0, ACCESS_GRANTED),
        (900, ACCESS_GRANTED),
        (1, ACCESS_DENIED),
    ] {
        clock.sleep(sleep).unwrap();
        assert_eq!(expected, result(&voter, &token, IS_AUTHENTICATED_RECENTLY));
    }
}

#[test]
fn testRecentlyAuthenticatedLifetimeIsConfigurable() {
    let token = proven("fully", time() - 120);

    for (lifetime, expected) in [(300, ACCESS_GRANTED), (60, ACCESS_DENIED)] {
        assert_eq!(
            expected,
            result(
                &voter(resolver(lifetime, 300)),
                &token,
                IS_AUTHENTICATED_RECENTLY
            )
        );
    }
}

#[test]
fn testRecentlyAuthenticatedVoteReasons() {
    let voter = voter(resolver(900, 300));

    let (_, granted) = vote(
        &voter,
        &proven("fully", time()),
        &[IS_AUTHENTICATED_RECENTLY],
    );
    assert_eq!(["The user authenticated recently."], granted.reasons[..]);

    for authenticated in ["fully", "remembered"] {
        let (_, denied) = vote(
            &voter,
            &get_token(authenticated),
            &[IS_AUTHENTICATED_RECENTLY],
        );
        assert_eq!(
            ["The user is not authenticated recently enough."],
            denied.reasons[..]
        );
    }
}

#[test]
fn testVeryRecentlyAuthenticatedHasItsOwnShorterLifetime() {
    let voter = voter(resolver(900, 60));

    let token = proven("fully", time() - 30);
    assert_eq!(
        ACCESS_GRANTED,
        result(&voter, &token, IS_AUTHENTICATED_RECENTLY)
    );
    assert_eq!(
        ACCESS_GRANTED,
        result(&voter, &token, IS_AUTHENTICATED_VERY_RECENTLY)
    );

    proofs(&token, &[(UNSPECIFIED, time() - 120)]);
    assert_eq!(
        ACCESS_GRANTED,
        result(&voter, &token, IS_AUTHENTICATED_RECENTLY)
    );
    assert_eq!(
        ACCESS_DENIED,
        result(&voter, &token, IS_AUTHENTICATED_VERY_RECENTLY)
    );
}

#[test]
fn testVeryRecentlyAuthenticatedIsDeniedForARememberedToken() {
    let token = proven("remembered", time());

    let voter = voter(resolver(900, 60));

    assert_eq!(
        ACCESS_DENIED,
        result(&voter, &token, IS_AUTHENTICATED_VERY_RECENTLY)
    );
}

#[rstest]
#[case::recently("fully", IS_AUTHENTICATED_RECENTLY, Some(IS_AUTHENTICATED_RECENTLY))]
#[case::very_recently(
    "fully",
    IS_AUTHENTICATED_VERY_RECENTLY,
    Some(IS_AUTHENTICATED_VERY_RECENTLY)
)]
#[case::fully_when_remembered("remembered", IS_AUTHENTICATED_FULLY, Some(IS_AUTHENTICATED_FULLY))]
#[case::fully_when_anonymous("none", IS_AUTHENTICATED_FULLY, None)]
#[case::fully_when_a_guest("offline", IS_AUTHENTICATED_FULLY, None)]
#[case::remembered_when_anonymous("none", IS_AUTHENTICATED_REMEMBERED, None)]
#[case::impersonator("fully", IS_IMPERSONATOR, None)]
fn testADenialSaysWhetherAReAuthenticationCanCureIt(
    #[case] authenticated: &str,
    #[case] attribute: &str,
    #[case] cured_attribute: Option<&str>,
) {
    let (result, vote) = vote(
        &voter(resolver(900, 60)),
        &get_token(authenticated),
        &[attribute],
    );

    assert_eq!(ACCESS_DENIED, result);
    assert_eq!(cured_attribute, vote.re_authentication_attribute());
}

#[test]
fn testAGrantSaysNothingAboutReAuthentication() {
    let (result, vote) = vote(
        &voter(resolver(900, 300)),
        &proven("fully", time()),
        &[IS_AUTHENTICATED_RECENTLY],
    );

    assert_eq!(ACCESS_GRANTED, result);
    assert_eq!(None, vote.re_authentication_attribute());
}

#[test]
fn testVeryRecentlyAuthenticatedVoteReasons() {
    let voter = voter(resolver(900, 60));

    for (time, reason) in [
        (time(), "The user authenticated very recently."),
        (time() - 120, "The user did not authenticate very recently."),
    ] {
        let (_, vote) = vote(
            &voter,
            &proven("fully", time),
            &[IS_AUTHENTICATED_VERY_RECENTLY],
        );
        assert_eq!([reason], vote.reasons[..]);
    }
}

#[test]
fn testACustomTrustResolverDecidesVeryRecency() {
    // "very recently" is where a policy asks for a stronger proof rather
    // than a shorter time
    let token = proven("fully", time() - 100_000);

    let voter = voter(CustomTrustResolver {
        very_recently: Arc::new(Mutex::new(Some(true))),
        ..CustomTrustResolver::default()
    });

    assert_eq!(
        ACCESS_GRANTED,
        result(&voter, &token, IS_AUTHENTICATED_VERY_RECENTLY)
    );
    assert_eq!(
        ACCESS_DENIED,
        result(&voter, &token, IS_AUTHENTICATED_RECENTLY)
    );
    assert_eq!(
        ACCESS_DENIED,
        result(
            &voter,
            &get_token("remembered"),
            IS_AUTHENTICATED_VERY_RECENTLY
        )
    );
}

/// The vote of a legacy trust resolver is a denial, with one deprecation.
fn assert_deprecated(trust_resolver: CustomTrustResolver, method: &str, attribute: &str) {
    let token = proven("fully", time());

    let (denied, deprecations) = collect(|| result(&voter(trust_resolver), &token, attribute));

    assert_eq!(ACCESS_DENIED, denied);
    assert_eq!(1, deprecations.len());
    assert_eq!(
        format!(
            "Since symfony/security-core 8.2: Not implementing \"AuthenticationTrustResolverInterface@anonymous::{method}()\" is deprecated, the method will be added to the interface in 9.0; \"{attribute}\" is denied until then."
        ),
        String::from_utf8_lossy(&deprecations[0].message)
    );
}

#[test]
fn testATrustResolverWithoutTheVeryRecentlyMethodIsDeprecatedAndDenies() {
    let legacy_trust_resolver = CustomTrustResolver {
        legacy: true,
        recently: Arc::new(Mutex::new(Some(true))),
        ..CustomTrustResolver::default()
    };

    assert_deprecated(
        legacy_trust_resolver,
        "isAuthenticatedVeryRecently",
        IS_AUTHENTICATED_VERY_RECENTLY,
    );
}

#[test]
fn testNoReAuthenticationIsRequestedWhenTheTrustResolverCannotTellRecency() {
    let legacy_trust_resolver = CustomTrustResolver {
        legacy: true,
        ..CustomTrustResolver::default()
    };

    let (result, vote) = vote(
        &voter(legacy_trust_resolver),
        &get_token("fully"),
        &[IS_AUTHENTICATED_RECENTLY],
    );
    assert_eq!(ACCESS_DENIED, result);
    assert_eq!(None, vote.re_authentication_attribute());
}

#[test]
fn testAReAuthenticationCanReplaceALegacyToken() {
    let token: TokenRef = Arc::new(FakeCustomToken);
    assert_eq!(None, token.get_authentication_proofs());
    let voter = voter(resolver(900, 60));
    let fresh_token = get_token("fully");
    proofs(&fresh_token, &[(PASSWORD, time())]);

    for attribute in [IS_AUTHENTICATED_RECENTLY, IS_AUTHENTICATED_VERY_RECENTLY] {
        let (result, denied) = vote(&voter, &token, &[attribute]);
        assert_eq!(ACCESS_DENIED, result);
        assert_eq!(Some(attribute), denied.re_authentication_attribute());

        let (result, granted) = vote(&voter, &fresh_token, &[attribute]);
        assert_eq!(ACCESS_GRANTED, result);
        assert_eq!(None, granted.re_authentication_attribute());
    }
}

#[test]
fn testACustomRecencyPolicyDoesNotRequireTokenProofMethods() {
    let token: TokenRef = Arc::new(FakeCustomToken);
    let recent = Arc::new(Mutex::new(Some(false)));
    let voter = voter(CustomTrustResolver {
        recently: Arc::clone(&recent),
        very_recently: Arc::clone(&recent),
        ..CustomTrustResolver::default()
    });

    for attribute in [IS_AUTHENTICATED_RECENTLY, IS_AUTHENTICATED_VERY_RECENTLY] {
        *recent.lock().unwrap() = Some(false);
        let (result, denied) = vote(&voter, &token, &[attribute]);
        assert_eq!(ACCESS_DENIED, result);
        assert_eq!(Some(attribute), denied.re_authentication_attribute());

        *recent.lock().unwrap() = Some(true);
        let (result, granted) = vote(&voter, &token, &[attribute]);
        assert_eq!(ACCESS_GRANTED, result);
        assert_eq!(None, granted.re_authentication_attribute());
    }
}

/// `new class extends AuthenticationTrustResolver { public function
/// isAuthenticatedRecently() { return true; } }`.
fn always_recent() -> CustomTrustResolver {
    CustomTrustResolver {
        recently: Arc::new(Mutex::new(Some(true))),
        ..CustomTrustResolver::default()
    }
}

#[test]
fn testACustomTrustResolverDecidesRecency() {
    // the token is stale by the default strategy, but this resolver trusts
    // it anyway
    let token = proven("fully", time() - 100_000);

    assert_eq!(
        ACCESS_GRANTED,
        result(&voter(always_recent()), &token, IS_AUTHENTICATED_RECENTLY)
    );
}

#[test]
fn testATrustResolverWithoutTheMethodIsDeprecatedAndDenies() {
    let legacy_trust_resolver = CustomTrustResolver {
        legacy: true,
        ..CustomTrustResolver::default()
    };

    assert_deprecated(
        legacy_trust_resolver,
        "isAuthenticatedRecently",
        IS_AUTHENTICATED_RECENTLY,
    );
}

#[test]
fn testACustomTrustResolverCannotGrantOnARememberedToken() {
    // the invariant belongs to the attribute, so the voter enforces it
    // whatever strategy the trust resolver implements
    let token = proven("remembered", time());

    assert_eq!(
        ACCESS_DENIED,
        result(&voter(always_recent()), &token, IS_AUTHENTICATED_RECENTLY)
    );
}

#[rstest]
#[case::remembered_is_not_fully_authenticated(
    "remembered",
    &["IS_AUTHENTICATED_FULLY"],
    "The user is not fully authenticated."
)]
#[case::null_token_is_neither(
    "none",
    &["IS_AUTHENTICATED_REMEMBERED"],
    "The user is neither fully authenticated nor remembered."
)]
#[case::null_token_is_not_authenticated(
    "none",
    &["IS_AUTHENTICATED"],
    "The user is not authenticated."
)]
#[case::fully_is_not_remembered("fully", &["IS_REMEMBERED"], "The user is not remembered.")]
#[case::fully_is_not_impersonating(
    "fully",
    &["IS_IMPERSONATOR"],
    "The user is not impersonating another user."
)]
// only the strictest failing attribute is reported, whatever order they
// came in
#[case::fully_beats_impersonator(
    "remembered",
    &["IS_IMPERSONATOR", "IS_AUTHENTICATED_FULLY"],
    "The user is not fully authenticated."
)]
#[case::recently_beats_fully(
    "remembered",
    &["IS_AUTHENTICATED_FULLY", "IS_AUTHENTICATED_RECENTLY"],
    "The user is not authenticated recently enough."
)]
#[case::very_recently_beats_recently(
    "fully",
    &["IS_AUTHENTICATED_RECENTLY", "IS_AUTHENTICATED_VERY_RECENTLY"],
    "The user did not authenticate very recently."
)]
#[case::unrelated_attributes_are_ignored(
    "remembered",
    &["ROLE_ADMIN", "IS_AUTHENTICATED_FULLY"],
    "The user is not fully authenticated."
)]
fn testTheDenialReasonNamesTheStrictestAttributeThatFailed(
    #[case] authenticated: &str,
    #[case] attributes: &[&str],
    #[case] expected_reason: &str,
) {
    let (_, vote) = vote(
        &voter(resolver(900, 300)),
        &get_token(authenticated),
        attributes,
    );

    assert_eq!([expected_reason], vote.reasons[..]);
}
