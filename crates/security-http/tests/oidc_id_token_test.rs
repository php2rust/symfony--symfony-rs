//! `Tests\Authenticator\Oidc\OidcIdTokenTest`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/Oidc/OidcIdTokenTest.php

use php2rs_compatibility_tools::value::clock::time;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_http::access_token::oidc::jose::base64url_encode;
use php2rs_rustfony_security_http::authenticator::oidc::OidcIdToken;
use rstest::rstest;
use symfony_security_core::Error;

use crate::oidc_support::{ec_jwk, es256, json, merge, mock_clock, sign, string_at, without};

const ISSUER: &str = "https://provider.example.com";
const CLIENT_ID: &str = "my-client-id";

/// Any PSR-20 clock does: `decode()` never reads it.
fn create_id_token() -> OidcIdToken {
    id_token_at("now", 0)
}

fn id_token_at(now: &str, allowed_time_drift: i64) -> OidcIdToken {
    OidcIdToken::new(mock_clock(now).unwrap(), allowed_time_drift)
}

fn build_jwt(claims: &PhpArray) -> String {
    sign(
        &json(claims),
        php_array!["alg" => "ES256"],
        &ec_jwk(),
        es256(),
    )
}

/// The claims of a token that is valid now.
fn valid_claims() -> PhpArray {
    php_array![
        "iss" => ISSUER,
        "sub" => "user-42",
        "aud" => CLIENT_ID,
        "exp" => time() + 3600,
        "iat" => time(),
    ]
}

/// The claims of a token that is valid at 1750000000.
fn dated_claims() -> PhpArray {
    merge(
        &valid_claims(),
        &php_array!["exp" => 1_750_003_600, "iat" => 1_750_000_000],
    )
}

fn validate(claims: &PhpArray, nonce: Option<&str>) -> Result<(), Error> {
    create_id_token().validate_claims(claims, ISSUER, CLIENT_ID, nonce, None)
}

/// With a `max_age` of 300 seconds.
fn validate_max_age(id_token: &OidcIdToken, claims: &PhpArray) -> Result<(), Error> {
    id_token.validate_claims(claims, ISSUER, CLIENT_ID, None, Some(300))
}

fn assert_rejected<T: std::fmt::Debug>(result: Result<T, Error>, message: &str) {
    let e = result.unwrap_err();

    assert!(e.is_authentication_exception(), "{e:?}");
    assert!(e.message.contains(message), "{e:?}");
}

#[rstest]
fn testDecode() {
    let jwt = build_jwt(&php_array!["sub" => "user-42", "email" => "test@example.com"]);

    let claims = create_id_token().decode(&jwt).unwrap();

    assert_eq!("user-42", string_at(&claims, "sub"));
    assert_eq!("test@example.com", string_at(&claims, "email"));
}

#[rstest]
fn testDecodeInvalidFormat() {
    assert_rejected(
        create_id_token().decode("not-a-jwt"),
        "Invalid ID token format",
    );
}

#[rstest]
fn testDecodeInvalidBase64() {
    assert_rejected(
        create_id_token().decode("header.!!!invalid!!!.signature"),
        "",
    );
}

#[rstest]
fn testDecodeInvalidJson() {
    let jwt = [&b"{\"alg\":\"RS256\"}"[..], b"not-json", b"sig"]
        .map(base64url_encode)
        .join(".");

    assert_rejected(create_id_token().decode(&jwt), "Invalid ID token payload");
}

#[rstest]
fn testValidateClaims() {
    let claims = merge(&valid_claims(), &php_array!["nonce" => "expected-nonce"]);

    validate(&claims, Some("expected-nonce")).unwrap();
}

#[rstest]
fn testValidateClaimsWithArrayAudience() {
    let claims = merge(
        &valid_claims(),
        &php_array!["aud" => php_array!["other-client", CLIENT_ID], "azp" => CLIENT_ID],
    );

    validate(&claims, None).unwrap();
}

/// OIDC Core 1.0, Section 3.1.3.7 item 3 is a SHOULD, and the audience is
/// already checked, so a missing "azp" claim must not reject the token.
#[rstest]
fn testValidateClaimsAllowsMultipleAudiencesWithoutAzp() {
    let claims = merge(
        &valid_claims(),
        &php_array!["aud" => php_array!["other-client", CLIENT_ID]],
    );

    validate(&claims, None).unwrap();
}

#[rstest]
fn testValidateClaimsWrongAzp() {
    let claims = merge(&valid_claims(), &php_array!["azp" => "another-client"]);

    assert_rejected(validate(&claims, None), "azp");
}

#[rstest]
fn testValidateClaimsWithoutNonce() {
    validate(&valid_claims(), None).unwrap();
}

#[rstest]
fn testValidateClaimsWrongIssuer() {
    let claims = merge(
        &valid_claims(),
        &php_array!["iss" => "https://evil.example.com"],
    );

    assert_rejected(validate(&claims, None), "Invalid ID token");
}

/// "sub" is REQUIRED by OIDC Core 1.0, Section 2, and the whole login is
/// about it.
#[rstest]
fn testValidateClaimsMissingSub() {
    assert_rejected(
        validate(&without(&valid_claims(), "sub"), None),
        "The following claims are mandatory: sub.",
    );
}

#[rstest]
#[case(Value::from(""))]
#[case(Value::from(42))]
#[case(Value::Null)]
fn testValidateClaimsRejectsAnEmptyOrNonStringSub(#[case] sub: Value) {
    let claims = merge(&valid_claims(), &php_array!["sub" => sub]);

    assert_rejected(
        validate(&claims, None),
        "the \"sub\" claim must be a non-empty string",
    );
}

#[rstest]
fn testValidateClaimsMissingIssuer() {
    let claims = without(&without(&valid_claims(), "iss"), "sub");

    assert_rejected(validate(&claims, None), "Invalid ID token");
}

#[rstest]
fn testValidateClaimsWrongAudience() {
    let claims = merge(&valid_claims(), &php_array!["aud" => "wrong-client-id"]);

    assert_rejected(validate(&claims, None), "Invalid ID token");
}

#[rstest]
fn testValidateClaimsExpired() {
    let claims = merge(&valid_claims(), &php_array!["exp" => time() - 3600]);

    assert_rejected(validate(&claims, None), "Invalid ID token");
}

#[rstest]
fn testValidateClaimsMissingExp() {
    assert_rejected(
        validate(&without(&valid_claims(), "exp"), None),
        "Invalid ID token",
    );
}

#[rstest]
fn testValidateClaimsMissingIssuedAt() {
    assert_rejected(
        validate(&without(&valid_claims(), "iat"), None),
        "Invalid ID token",
    );
}

#[rstest]
#[case::issued_at("iat")]
#[case::not_before("nbf")]
fn testValidateClaimsRejectsFutureTimeClaims(#[case] claim: &str) {
    let claims = merge(
        &merge(&dated_claims(), &php_array!["iat" => 1_749_999_999]),
        &php_array![claim => 1_750_000_001],
    );

    assert_rejected(
        id_token_at("@1750000000", 0).validate_claims(&claims, ISSUER, CLIENT_ID, None, None),
        "Invalid ID token",
    );
}

#[rstest]
fn testValidateClaimsAllowsTimeDrift() {
    let claims = merge(
        &dated_claims(),
        &php_array!["iat" => 1_750_000_001, "nbf" => 1_750_000_001],
    );

    id_token_at("@1750000000", 2)
        .validate_claims(&claims, ISSUER, CLIENT_ID, None, None)
        .unwrap();
}

#[rstest]
fn testValidateClaimsWrongNonce() {
    let claims = merge(&valid_claims(), &php_array!["nonce" => "wrong-nonce"]);

    assert_rejected(validate(&claims, Some("expected-nonce")), "nonce");
}

#[rstest]
fn testValidateClaimsMissingNonceWhenExpected() {
    assert_rejected(validate(&valid_claims(), Some("expected-nonce")), "nonce");
}

/// The token is still valid one second before it expires, and expired one
/// second after.
#[rstest]
fn testValidateClaimsUsesTheInjectedClock() {
    let claims = merge(
        &dated_claims(),
        &php_array!["exp" => 1_750_000_000, "iat" => 1_749_990_000],
    );
    let validate_at =
        |now| id_token_at(now, 0).validate_claims(&claims, ISSUER, CLIENT_ID, None, None);

    validate_at("@1749999999").unwrap();
    assert_rejected(validate_at("@1750000001"), "The token expired");
}

/// The user authenticated exactly `max_age` seconds before the injected clock's
/// now, and one second too early for a clock one second later.
#[rstest]
fn testValidateClaimsChecksMaxAgeWithTheInjectedClock() {
    let claims = merge(&dated_claims(), &php_array!["auth_time" => 1_749_999_700]);

    validate_max_age(&id_token_at("@1750000000", 0), &claims).unwrap();
    assert_rejected(
        validate_max_age(&id_token_at("@1750000001", 0), &claims),
        "max_age",
    );
}

/// 302 seconds elapsed, accepted with `max_age` 300 and a 2-second drift
/// allowance.
#[rstest]
fn testValidateClaimsMaxAgeAllowsTimeDrift() {
    let claims = merge(&dated_claims(), &php_array!["auth_time" => 1_749_999_698]);

    validate_max_age(&id_token_at("@1750000000", 2), &claims).unwrap();
}

#[rstest]
fn testValidateClaimsMissingAuthTimeWhenMaxAgeRequested() {
    assert_rejected(
        validate_max_age(&id_token_at("@1750000000", 0), &dated_claims()),
        "auth_time",
    );
}

#[rstest]
fn testValidateClaimsRejectsANonNumericAuthTime() {
    let claims = merge(&dated_claims(), &php_array!["auth_time" => "yesterday"]);

    assert_rejected(
        validate_max_age(&id_token_at("@1750000000", 0), &claims),
        "auth_time",
    );
}
