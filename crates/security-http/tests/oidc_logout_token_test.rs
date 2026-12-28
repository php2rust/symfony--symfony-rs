//! `Tests\Oidc\OidcLogoutTokenTest`.
//!
//! Upstream: symfony/security-http Tests/Oidc/OidcLogoutTokenTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_http::oidc::OidcLogoutToken;
use php2rs_rustfony_security_http::oidc::oidc_logout_token::EVENT;
use rstest::rstest;
use symfony_security_core::Error;

use crate::oidc_support::{filter_null, merge, mock_clock};

const ISSUER: &str = "https://provider.example.com";
const AUDIENCE: &str = "client-id";

fn validate(claims: &PhpArray) -> Result<String, Error> {
    let defaults = php_array![
        "iss" => ISSUER,
        "sub" => "user-42",
        "aud" => AUDIENCE,
        "iat" => 1_758_350_000,
        "exp" => 1_758_400_000,
        "jti" => "a9c6f0e0-0d3e-4f0e-9a1e-2f5f3a0b7c11",
        "events" => php_array![EVENT => PhpArray::new()],
        "sid" => "session-42",
    ];

    OidcLogoutToken::new(mock_clock("@1758350010").unwrap(), 0).validate_claims(
        &filter_null(&merge(&defaults, claims)),
        ISSUER,
        AUDIENCE,
    )
}

fn assert_rejected(claims: &PhpArray, message: &str) {
    let e = validate(claims).unwrap_err();

    assert!(e.is_authentication_exception(), "{e:?}");
    assert!(e.message.contains(message), "{e:?}");
}

#[rstest]
fn testValidateClaimsReturnsTheSessionThatEnded() {
    assert_eq!("session-42", validate(&PhpArray::new()).unwrap());
}

#[rstest]
fn testValidateClaimsRejectsAnExpiredToken() {
    assert_rejected(&php_array!["exp" => 1_758_300_000], "Invalid logout token");
}

#[rstest]
fn testValidateClaimsRejectsATokenOfAnotherIssuer() {
    assert_rejected(
        &php_array!["iss" => "https://attacker.example.com"],
        "Invalid logout token",
    );
}

#[rstest]
fn testValidateClaimsRejectsATokenMeantForAnotherClient() {
    assert_rejected(
        &php_array!["aud" => "another-client"],
        "Invalid logout token",
    );
}

/// Back-Channel Logout 1.0, Section 2.4.
#[rstest]
#[case::iss("iss")]
#[case::aud("aud")]
#[case::iat("iat")]
#[case::exp("exp")]
#[case::jti("jti")]
#[case::events("events")]
fn testValidateClaimsRejectsATokenMissingAMandatoryClaim(#[case] claim: &str) {
    assert_rejected(&php_array![claim => Value::Null], "Invalid logout token");
}

/// Section 2.4: an ID token replayed as a logout token is what this catches.
#[rstest]
fn testValidateClaimsRejectsATokenCarryingANonce() {
    assert_rejected(
        &php_array!["nonce" => "n-0S6_WzA2Mj"],
        "it carries a \"nonce\" claim, which only an ID token does",
    );
}

#[rstest]
#[case::another_event(Value::Array(php_array![
    "https://schemas.openid.net/secevent/caep/event-type/session-revoked" => PhpArray::new(),
]))]
#[case::no_member_at_all(Value::Array(PhpArray::new()))]
#[case::not_an_object(Value::from("http://schemas.openid.net/event/backchannel-logout"))]
#[case::a_member_that_is_not_an_object(Value::Array(php_array![EVENT => "now"]))]
fn testValidateClaimsRejectsATokenWhoseEventsDoNotAnnounceALogout(#[case] events: Value) {
    assert_rejected(
        &php_array!["events" => events],
        "the \"events\" claim must be an object carrying the \"http://schemas.openid.net/event/backchannel-logout\" member",
    );
}

#[rstest]
#[case::absent(Value::Null)]
#[case::empty(Value::from(""))]
#[case::not_a_string(Value::from(42))]
fn testValidateClaimsRejectsATokenThatDoesNotNameASession(#[case] sid: Value) {
    assert_rejected(
        &php_array!["sid" => sid],
        "the \"sid\" claim must be a non-empty string",
    );
}
