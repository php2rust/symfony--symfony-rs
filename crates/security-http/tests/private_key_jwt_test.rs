//! `Tests\OAuth2\ClientAuthentication\PrivateKeyJwtTest`.
//!
//! Upstream: symfony/security-http Tests/OAuth2/ClientAuthentication/PrivateKeyJwtTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_security_http::access_token::oidc::jose::{Es256, Jwk};
use php2rs_rustfony_security_http::oauth2::client_authentication::abstract_client_assertion::ASSERTION_TYPE;
use php2rs_rustfony_security_http::oauth2::client_authentication::{
    ClientAuthenticationInterface, PrivateKeyJwt,
};
use rstest::rstest;

use crate::oidc_support::{
    array_at, at, decode_header, decode_payload, ec_jwk, foreign_ec_jwk, issuer_discovery, merge,
    mock_clock, public_key, string_at, timestamp, verifies,
};

const TOKEN_URL: &str = "https://provider.example.com/token";

fn create_client_authentication(announced_issuer: Option<&str>) -> PrivateKeyJwt {
    PrivateKeyJwt::new(
        ec_jwk(),
        "ES256",
        60,
        None,
        announced_issuer.map(issuer_discovery),
    )
    .unwrap()
}

fn authenticate(authentication: &PrivateKeyJwt, body: PhpArray) -> PhpArray {
    authentication
        .authenticate("test-client-id", TOKEN_URL, php_array!["body" => body])
        .unwrap()
}

/// The `client_assertion` of a request with an empty body.
fn create_assertion(authentication: &PrivateKeyJwt) -> String {
    let options = authenticate(authentication, PhpArray::new());
    string_at(&array_at(&options, "body"), "client_assertion")
}

/// `new PrivateKeyJwt($key, $algorithm, $lifetime)` throws.
fn assert_not_created(key: PhpArray, algorithm: &str, lifetime: i64, message: &str) {
    let e = PrivateKeyJwt::new(Jwk::new(key).unwrap(), algorithm, lifetime, None, None)
        .err()
        .unwrap();

    assert!(e.is_a("InvalidArgumentException"), "{e:?}");
    assert!(e.message.contains(message), "{e:?}");
}

/// The assertion is made at 2026-09-08 10:00:00 and expires 30 seconds later.
fn assert_dated(assertion: &str) {
    let claims = decode_payload(assertion);

    assert_eq!(
        Value::from(timestamp("2026-09-08 10:00:00 UTC")),
        at(&claims, "iat")
    );
    assert_eq!(
        Value::from(timestamp("2026-09-08 10:00:30 UTC")),
        at(&claims, "exp")
    );
}

#[rstest]
fn testSendsTheAssertionInTheBodyAndLeavesTheRestOfItAlone() {
    let options = authenticate(
        &create_client_authentication(None),
        php_array!["grant_type" => "authorization_code", "client_id" => "test-client-id"],
    );

    let body = array_at(&options, "body");
    assert_eq!(
        "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
        string_at(&body, "client_assertion_type")
    );
    assert_eq!(ASSERTION_TYPE, string_at(&body, "client_assertion_type"));
    assert_eq!("authorization_code", string_at(&body, "grant_type"));
    assert_eq!("test-client-id", string_at(&body, "client_id"));
    assert!(!options.contains_key(&Key::from("auth_basic")));
}

/// The client is both the issuer and the subject of the assertion.
///
/// RFC 7523, Section 3 also makes the token endpoint the request goes to the
/// audience, so that the provider it is sent to is the only one that can use
/// it.
#[rstest]
fn testNamesTheClientAsIssuerAndSubjectAndTheTokenEndpointAsAudience() {
    let claims = decode_payload(&create_assertion(&create_client_authentication(None)));

    assert_eq!("test-client-id", string_at(&claims, "iss"));
    assert_eq!("test-client-id", string_at(&claims, "sub"));
    assert_eq!(TOKEN_URL, string_at(&claims, "aud"));
}

/// An assertion signed with the client's key does not verify against another
/// key pair.
#[rstest]
fn testSignsTheAssertionWithThePrivateKeyOfTheClient() {
    let assertion = create_assertion(&create_client_authentication(None));
    let foreign = Jwk::new(public_key(&foreign_ec_jwk(), &PhpArray::new())).unwrap();

    assert!(verifies(&Es256, &ec_jwk(), &assertion));
    assert!(!verifies(&Es256, &foreign, &assertion));
    assert_eq!(php_array!["alg" => "ES256"], decode_header(&assertion));
}

/// A client that publishes several keys makes the provider pick the right one
/// by naming it.
///
/// OIDC Core 1.0, Section 10.1 covers this; a client that publishes a single
/// unnamed key sends no "kid" at all rather than an empty one.
#[rstest]
fn testSetsTheKeyIdentifierHeaderOnlyWhenTheKeyCarriesOne() {
    let key = merge(ec_jwk().all(), &php_array!["kid" => "client-signing-key"]);
    let named = PrivateKeyJwt::new(Jwk::new(key).unwrap(), "ES256", 60, None, None).unwrap();

    assert_eq!(
        "client-signing-key",
        string_at(&decode_header(&create_assertion(&named)), "kid")
    );

    let unnamed = create_assertion(&create_client_authentication(None));

    assert!(!decode_header(&unnamed).contains_key(&Key::from("kid")));
}

#[rstest]
fn testDatesTheAssertionWithTheClockAndExpiresItAfterTheGivenLifetime() {
    let clock = mock_clock("2026-09-08 10:00:00");

    assert_dated(&create_assertion(
        &PrivateKeyJwt::new(ec_jwk(), "ES256", 30, clock, None).unwrap(),
    ));
}

#[rstest]
fn testDatesTheAssertionWithTheCurrentTimeWithoutAClock() {
    let _clock =
        php2rs_compatibility_tools::value::clock::mock(timestamp("2026-09-08 10:00:00 UTC"));

    assert_dated(&create_assertion(
        &PrivateKeyJwt::new(ec_jwk(), "ES256", 30, None, None).unwrap(),
    ));
}

/// The "jti" is what a provider rejects a replayed assertion on.
///
/// RFC 7523, Section 3, item 7 defines it, so two assertions must never share
/// one, not even when they are built in the same second for the same request.
#[rstest]
fn testGivesEveryAssertionAnIdentifierOfItsOwn() {
    let clock = mock_clock("2026-09-08 10:00:00");
    let authentication = PrivateKeyJwt::new(ec_jwk(), "ES256", 60, clock, None).unwrap();
    let jti = || string_at(&decode_payload(&create_assertion(&authentication)), "jti");

    let first = jti();
    assert_ne!("", first);
    assert_ne!(first, jti());
}

/// A MAC algorithm would sign with the secret the provider also holds.
///
/// Only the client is supposed to be able to make this signature, which is
/// the whole point of the method.
#[rstest]
fn testRejectsAMacAlgorithm() {
    assert_not_created(
        ec_jwk().all().clone(),
        "HS256",
        60,
        "The \"HS256\" algorithm cannot sign a \"private_key_jwt\" client assertion. Use one of \"RS256\", \"RS384\", \"RS512\", \"ES256\", \"ES384\", \"ES512\", \"PS256\", \"PS384\", \"PS512\".",
    );
}

#[rstest]
fn testRejectsAnUnknownAlgorithm() {
    assert_not_created(
        ec_jwk().all().clone(),
        "none",
        60,
        "The \"none\" algorithm cannot sign a \"private_key_jwt\" client assertion.",
    );
}

#[rstest]
fn testRejectsAPublicKey() {
    assert_not_created(
        public_key(&foreign_ec_jwk(), &PhpArray::new()),
        "ES256",
        60,
        "the given JWK has no \"d\" parameter: it is the public key",
    );
}

#[rstest]
fn testRejectsAKeyOfTheWrongType() {
    assert_not_created(
        php_array!["kty" => "RSA", "n" => "xGkQ", "e" => "AQAB", "d" => "Vh6-Q"],
        "ES256",
        60,
        "The \"ES256\" algorithm signs with a key of the \"EC\" type, and the given JWK is of the \"RSA\" type.",
    );
}

#[rstest]
fn testRejectsAKeyOnTheWrongCurve() {
    assert_not_created(
        merge(ec_jwk().all(), &php_array!["crv" => "P-384"]),
        "ES256",
        60,
        "The \"ES256\" algorithm signs with a key on the \"P-256\" curve (RFC 7518, Section 3.4), and the given JWK is on the \"P-384\" curve.",
    );
}

#[rstest]
fn testRejectsASymmetricKeyForWhatItIs() {
    assert_not_created(
        php_array!["kty" => "oct", "k" => "c2VjcmV0"],
        "RS256",
        60,
        "The \"RS256\" algorithm signs with a key of the \"RSA\" type, and the given JWK is of the \"oct\" type.",
    );
}

#[rstest]
fn testRejectsALifetimeThatIsNotPositive() {
    assert_not_created(
        ec_jwk().all().clone(),
        "ES256",
        0,
        "The lifetime of an OAuth2 client assertion must be a positive number of seconds, got 0.",
    );
}

#[rstest]
fn testReportsItsMethod() {
    assert_eq!(
        "private_key_jwt",
        create_client_authentication(None).get_method()
    );
}

/// FAPI 2.0 Security Profile, Section 5.3.2.1 takes the
/// issuer and nothing else: an assertion made for one endpoint of a provider
/// authenticates the client at every other endpoint of that same provider.
#[rstest]
fn testNamesTheIssuerTheProviderAnnouncesAsAudienceWhenOneIsGiven() {
    let assertion = create_assertion(&create_client_authentication(Some(
        "https://provider.example.com",
    )));

    assert_eq!(
        "https://provider.example.com",
        string_at(&decode_payload(&assertion), "aud")
    );
}

/// The announced spelling, not the configured one: the discovery compares the
/// two ignoring a trailing slash, so the audience a provider verifies against
/// is the one it writes itself.
#[rstest]
fn testNamesTheAnnouncedIssuerEvenWhenItEndsWithASlash() {
    let assertion = create_assertion(&create_client_authentication(Some(
        "https://provider.example.com/",
    )));

    assert_eq!(
        "https://provider.example.com/",
        string_at(&decode_payload(&assertion), "aud")
    );
}

/// draft-ietf-oauth-rfc7523bis: "Client authentication JWTs SHOULD be
/// explicitly typed".
#[rstest]
fn testTypesTheAssertionExplicitlyWhenItNamesTheIssuer() {
    let assertion = create_assertion(&create_client_authentication(Some(
        "https://provider.example.com",
    )));

    assert_eq!(
        "client-authentication+jwt",
        string_at(&decode_header(&assertion), "typ")
    );
}

/// The type signals compliance with draft-ietf-oauth-rfc7523bis, which
/// forbids the token endpoint as the audience.
#[rstest]
fn testTypesNothingWhenTheAssertionNamesTheEndpoint() {
    let assertion = create_assertion(&create_client_authentication(None));

    assert!(!decode_header(&assertion).contains_key(&Key::from("typ")));
}
