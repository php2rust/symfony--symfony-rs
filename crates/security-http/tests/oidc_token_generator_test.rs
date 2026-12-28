//! Port of Symfony\Component\Security\Http\Tests\AccessToken\Oidc\OidcTokenGeneratorTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Tests/AccessToken/Oidc/OidcTokenGeneratorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_security_http::access_token::AccessTokenHandlerInterface;
use php2rs_rustfony_security_http::access_token::oidc::jose::{
    AlgorithmManager, Es256, Es512, Jwk, JwkSet, Jws, base64url_decode,
};
use php2rs_rustfony_security_http::access_token::oidc::{
    OidcTokenGenerator, OidcTokenHandler, OidcTokenHandlerOptions,
};
use rstest::rstest;
use symfony_clock::{Clock, MockClock, PsrClockInterface};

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
    let Value::Array(claims) = php2rs_compatibility_tools::value::json::decode_assoc(
        jws.get_payload().unwrap().as_bytes(),
        512,
        false,
    )
    .unwrap() else {
        panic!("not an object");
    };
    claims
}

/// The handler checks the token type.
fn options(clock: Option<Arc<dyn PsrClockInterface>>) -> OidcTokenHandlerOptions {
    OidcTokenHandlerOptions {
        clock,
        enforce_at_jwt_type: Some(true),
        ..OidcTokenHandlerOptions::default()
    }
}

#[rstest]
fn testGenerate() {
    let algorithm_manager = AlgorithmManager::new(vec![Arc::new(Es256)]);
    let audience = vec!["Symfony OIDC".to_owned()];
    let issuers = vec!["https://www.example.com".to_owned()];
    let clock: Arc<dyn PsrClockInterface> =
        Arc::new(MockClock::new("1998-07-12T22:45:00+02:00", None).unwrap());

    let generator = OidcTokenGenerator::new(
        algorithm_manager.clone(),
        get_jwk_set(),
        audience.clone(),
        issuers.clone(),
        "sub",
        Some(Arc::clone(&clock)),
    )
    .unwrap();
    let handler = OidcTokenHandler::new(
        algorithm_manager,
        Some(get_jwk_set()),
        audience,
        issuers,
        options(Some(clock)),
    )
    .unwrap();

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
        vec!["Symfony OIDC".to_owned()],
        vec![
            "https://www.example1.com".to_owned(),
            "https://www.example2.com".to_owned(),
        ],
        "sub",
        None,
    )
    .unwrap();
    let e = generator
        .generate("john_doe", algorithm, issuer, ttl, not_before)
        .unwrap_err();
    assert!(e.is_a("InvalidArgumentException"));
    assert!(e.message.contains(expected_message), "{}", e.message);
}

#[rstest]
fn testDatesTheTokenWithTheSystemTimeWithoutAClock() {
    let _clock = php2rs_compatibility_tools::value::clock::mock(900_276_300);

    let generator = OidcTokenGenerator::new(
        AlgorithmManager::new(vec![Arc::new(Es256)]),
        get_jwk_set(),
        vec!["Symfony OIDC".to_owned()],
        vec!["https://www.example.com".to_owned()],
        "sub",
        None,
    )
    .unwrap();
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

/// A token of a generator for `audience`, and its handler.
fn generate_for(audience: &[&str]) -> (String, OidcTokenHandler) {
    let algorithm_manager = AlgorithmManager::new(vec![Arc::new(Es256)]);
    let audience: Vec<String> = audience.iter().map(|&a| a.to_owned()).collect();
    let issuers = vec!["https://www.example.com".to_owned()];

    let generator = OidcTokenGenerator::new(
        algorithm_manager.clone(),
        get_jwk_set(),
        audience.clone(),
        issuers.clone(),
        "sub",
        None,
    )
    .unwrap();
    let handler = OidcTokenHandler::new(
        algorithm_manager,
        Some(get_jwk_set()),
        audience,
        issuers,
        options(Some(Arc::new(Clock::new(None, None)))),
    )
    .unwrap();

    let token = generator
        .generate("john_doe", None, None, Some(3600), None)
        .unwrap();
    (token, handler)
}

#[rstest]
fn testGeneratesTokensCarryingTheAccessTokenType() {
    let (token, handler) = generate_for(&["Symfony OIDC"]);

    let header = base64url_decode(token.split('.').next().unwrap().as_bytes()).unwrap();
    assert_eq!(
        "{\"alg\":\"ES256\",\"typ\":\"at+jwt\"}",
        String::from_utf8(header).unwrap()
    );
    assert_eq!(
        "john_doe",
        handler
            .get_user_badge_from(&token)
            .unwrap()
            .get_user_identifier()
            .unwrap()
    );
}

/// The `aud` claim keeps the single-string form of RFC 7519 §4.1.3 when the
/// resource server answers for one identifier, and names them all when it
/// answers for several. (`'a string'` and `'a list of one'` are the same
/// audience list here.)
#[rstest]
#[case::a_string(&["Symfony OIDC"], s("Symfony OIDC"))]
#[case::a_list_of_one(&["Symfony OIDC"], s("Symfony OIDC"))]
#[case::a_list_of_several(
    &["Symfony OIDC", "https://api.example.com"],
    Value::Array(PhpArray::list([s("Symfony OIDC"), s("https://api.example.com")]))
)]
fn testGeneratesTokensNamingEveryDeclaredAudience(
    #[case] audience: &[&str],
    #[case] expected: Value,
) {
    let (token, handler) = generate_for(audience);

    let badge = handler.get_user_badge_from(&token).unwrap();

    assert!(
        expected.identical(
            badge
                .get_attributes()
                .unwrap()
                .get(&Key::from("aud"))
                .unwrap()
        )
    );
}

/// (The case `'a non-string'` cannot be written: an audience is a string.)
#[rstest]
#[case::an_empty_list(&[], "cannot be an empty list")]
#[case::an_empty_string(&[""], "must be a non-empty string or a list of non-empty strings")]
#[case::an_empty_string_among_others(
    &["https://api.example.com", ""],
    "must be a non-empty string or a list of non-empty strings"
)]
fn testRejectsAnAudienceNamingNothing(#[case] audience: &[&str], #[case] expected_message: &str) {
    let e = OidcTokenGenerator::new(
        AlgorithmManager::new(vec![Arc::new(Es256)]),
        get_jwk_set(),
        audience.iter().map(|&a| a.to_owned()).collect(),
        vec!["https://www.example.com".to_owned()],
        "sub",
        None,
    )
    .err()
    .unwrap();

    assert!(e.is_a("InvalidArgumentException"));
    assert!(e.message.contains(expected_message), "{}", e.message);
}
