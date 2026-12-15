//! Port of Symfony\Component\Security\Http\Tests\AccessToken\Oidc\OidcTokenGeneratorTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Tests/AccessToken/Oidc/OidcTokenGeneratorTest.php

use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use rstest::rstest;
use symfony_clock::{MockClock, PsrClockInterface};
use symfony_security_http::access_token::AccessTokenHandlerInterface;
use symfony_security_http::access_token::oidc::jose::{
    AlgorithmManager, Es256, Es512, Jwk, JwkSet, Jws,
};
use symfony_security_http::access_token::oidc::{OidcTokenGenerator, OidcTokenHandler};

fn s(value: &str) -> Value {
    Value::from(value)
}

/// `getJWKSet()`.
fn get_jwk_set() -> JwkSet {
    let mut values = PhpArray::new();
    values.insert("kty", s("EC"));
    values.insert("crv", s("P-256"));
    values.insert("x", s("FtgMtrsKDboRO-Zo0XC7tDJTATHVmwuf9GK409kkars"));
    values.insert("y", s("rWDE0ERU2SfwGYCo1DWWdgFEbZ0MiAXLRBBOzBgs_jY"));
    values.insert("d", s("4G7bRIiKih0qrFxc0dtvkHUll19tTyctoCR3eIbOrO0"));
    JwkSet::new(vec![Jwk::new(values).unwrap()])
}

/// `decodePayload($token)`.
fn decode_payload(token: &str) -> PhpArray {
    let jws = Jws::unserialize(token.as_bytes()).unwrap();
    let Value::Array(claims) =
        php_value::json::decode_assoc(jws.get_payload().unwrap().as_bytes(), 512, false).unwrap()
    else {
        panic!("not an object");
    };
    claims
}

#[rstest]
fn testGenerate() {
    let algorithm_manager = AlgorithmManager::new(vec![Arc::new(Es256)]);
    let audience = "Symfony OIDC";
    let issuers = vec!["https://www.example.com".to_owned()];
    let clock: Arc<dyn PsrClockInterface> =
        Arc::new(MockClock::new("1998-07-12T22:45:00+02:00", None).unwrap());

    let generator = OidcTokenGenerator::new(
        algorithm_manager.clone(),
        get_jwk_set(),
        audience,
        issuers.clone(),
        "sub",
        Some(Arc::clone(&clock)),
    );
    let handler = OidcTokenHandler::new(
        algorithm_manager,
        Some(get_jwk_set()),
        audience,
        issuers,
        "sub",
        None,
        Some(clock),
    );

    let token = generator
        .generate("john_doe", None, None, Some(3600), None)
        .unwrap();

    let badge = handler.get_user_badge_from(&token).unwrap();
    assert_eq!("john_doe", badge.get_user().unwrap().get_user_identifier());
    let mut expected = PhpArray::new();
    expected.insert("sub", s("john_doe"));
    expected.insert("iat", Value::Int(900_276_300));
    expected.insert("aud", s("Symfony OIDC"));
    expected.insert("iss", s("https://www.example.com"));
    expected.insert("exp", Value::Int(900_276_300 + 3600));
    assert!(
        Value::Array(expected).identical(&Value::Array(badge.get_attributes().unwrap().clone()))
    );
}

#[rstest]
#[case::no_algorithms(
    None,
    Some("https://www.example1.com"),
    None,
    None,
    "Please choose an algorithm. Available algorithms: \"ES256\", \"ES512\""
)]
#[case::invalid_algorithm(
    Some("ES384"),
    Some("https://www.example1.com"),
    None,
    None,
    "\"ES384\" is not a valid algorithm. Available algorithms: \"ES256\", \"ES512\""
)]
#[case::no_issuers(
    Some("ES256"),
    None,
    None,
    None,
    "Please choose an issuer. Available issuers: \"https://www.example1.com\", \"https://www.example2.com\""
)]
#[case::invalid_issuer(
    Some("ES256"),
    Some("https://www.invalid.com"),
    None,
    None,
    "\"https://www.invalid.com\" is not a valid issuer. Available issuers: \"https://www.example1.com\", \"https://www.example2.com\""
)]
#[case::invalid_ttl(Some("ES256"), Some("https://www.example1.com"), Some(-1), None, "Time to live must be a positive integer.")]
fn testGenerateWithInvalid(
    #[case] algorithm: Option<&str>,
    #[case] issuer: Option<&str>,
    #[case] ttl: Option<i64>,
    #[case] not_before: Option<i64>,
    #[case] expected_message: &str,
) {
    let generator = OidcTokenGenerator::new(
        AlgorithmManager::new(vec![Arc::new(Es256), Arc::new(Es512)]),
        get_jwk_set(),
        "Symfony OIDC",
        vec![
            "https://www.example1.com".to_owned(),
            "https://www.example2.com".to_owned(),
        ],
        "sub",
        None,
    );
    let e = generator
        .generate("john_doe", algorithm, issuer, ttl, not_before)
        .unwrap_err();
    assert!(e.is_a("InvalidArgumentException"));
    assert!(e.message.contains(expected_message), "{}", e.message);
}

#[rstest]
fn testDatesTheTokenWithTheSystemTimeWithoutAClock() {
    let _clock = php_value::clock::mock(900_276_300);

    let generator = OidcTokenGenerator::new(
        AlgorithmManager::new(vec![Arc::new(Es256)]),
        get_jwk_set(),
        "Symfony OIDC",
        vec!["https://www.example.com".to_owned()],
        "sub",
        None,
    );
    let claims = decode_payload(
        &generator
            .generate("john_doe", None, None, Some(3600), None)
            .unwrap(),
    );

    assert!(
        claims
            .get(&Key::from("iat"))
            .unwrap()
            .identical(&Value::Int(900_276_300))
    );
    assert!(
        claims
            .get(&Key::from("exp"))
            .unwrap()
            .identical(&Value::Int(900_276_300 + 3600))
    );
}
