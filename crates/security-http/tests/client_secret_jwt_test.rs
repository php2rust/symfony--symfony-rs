//! `Tests\OAuth2\ClientAuthentication\ClientSecretJwtTest`.
//!
//! Upstream: symfony/security-http Tests/OAuth2/ClientAuthentication/ClientSecretJwtTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_security_http::access_token::oidc::jose::{Hs256, Jwk, base64url_encode};
use php2rs_rustfony_security_http::oauth2::client_authentication::abstract_client_assertion::ASSERTION_TYPE;
use php2rs_rustfony_security_http::oauth2::client_authentication::{
    ClientAuthenticationInterface, ClientSecretJwt,
};
use rstest::rstest;

use crate::oidc_support::{
    array_at, at, decode_header, decode_payload, issuer_discovery, mock_clock, string_at,
    timestamp, verifies,
};

/// 32 bytes, the shortest secret RFC 7518, Section 3.2 allows "HS256" to be
/// keyed with.
const CLIENT_SECRET: &str = "a-client-secret-of-thirty-two-by";
const TOKEN_URL: &str = "https://provider.example.com/token";

fn create_client_authentication(announced_issuer: Option<&str>) -> ClientSecretJwt {
    ClientSecretJwt::new(
        CLIENT_SECRET,
        "HS256",
        60,
        mock_clock("2026-09-08 10:00:00"),
        announced_issuer.map(issuer_discovery),
    )
    .unwrap()
}

fn authenticate(authentication: &ClientSecretJwt, body: PhpArray) -> PhpArray {
    authentication
        .authenticate("test-client-id", TOKEN_URL, php_array!["body" => body])
        .unwrap()
}

/// The `client_assertion` of a request with an empty body.
fn create_assertion(authentication: &ClientSecretJwt) -> String {
    let options = authenticate(authentication, PhpArray::new());
    string_at(&array_at(&options, "body"), "client_assertion")
}

#[rstest]
fn testSendsTheAssertionInTheBodyAndNeverTheSecretItself() {
    let options = authenticate(
        &create_client_authentication(None),
        php_array!["grant_type" => "refresh_token", "client_id" => "test-client-id"],
    );

    let body = array_at(&options, "body");
    assert_eq!(ASSERTION_TYPE, string_at(&body, "client_assertion_type"));
    assert_eq!("refresh_token", string_at(&body, "grant_type"));
    assert!(!body.contains_key(&Key::from("client_secret")));
    assert!(!options.contains_key(&Key::from("auth_basic")));
    assert!(!string_at(&body, "client_assertion").contains(CLIENT_SECRET));
}

#[rstest]
fn testNamesTheClientAsIssuerAndSubjectAndTheTokenEndpointAsAudience() {
    let claims = decode_payload(&create_assertion(&create_client_authentication(None)));

    assert_eq!("test-client-id", string_at(&claims, "iss"));
    assert_eq!("test-client-id", string_at(&claims, "sub"));
    assert_eq!(TOKEN_URL, string_at(&claims, "aud"));
    assert_ne!("", string_at(&claims, "jti"));
    assert_eq!(
        Value::from(timestamp("2026-09-08 10:00:00 UTC")),
        at(&claims, "iat")
    );
    assert_eq!(
        Value::from(timestamp("2026-09-08 10:01:00 UTC")),
        at(&claims, "exp")
    );
}

/// The HMAC key is the octets of the UTF-8 representation of the client
/// secret.
///
/// OIDC Core 1.0, Section 9 defines it, so the provider verifies the
/// assertion with the secret it already holds and nothing has to be
/// registered for this method.
#[rstest]
fn testKeysTheHmacWithTheOctetsOfTheSecret() {
    let assertion = create_assertion(&create_client_authentication(None));
    let key = Jwk::new(php_array![
        "kty" => "oct",
        "k" => base64url_encode(CLIENT_SECRET.as_bytes()),
    ])
    .unwrap();

    assert!(verifies(&Hs256, &key, &assertion));
    assert_eq!(php_array!["alg" => "HS256"], decode_header(&assertion));
}

/// An asymmetric algorithm would make the client sign with a shared secret.
///
/// No key of that kind is meant to be one the provider also holds.
#[rstest]
fn testRejectsASignatureAlgorithm() {
    let e = ClientSecretJwt::new(CLIENT_SECRET, "RS256", 60, None, None)
        .err()
        .unwrap();

    assert!(e.is_a("InvalidArgumentException"), "{e:?}");
    assert_eq!(
        "The \"RS256\" algorithm cannot sign a \"client_secret_jwt\" client assertion. Use one of \"HS256\", \"HS384\", \"HS512\".",
        e.message
    );
}

/// The key of an HMAC must be at least as long as the digest it produces.
///
/// RFC 7518, Section 3.2 says so, or the secret and not the algorithm sets
/// the strength of the signature. The rule belongs to the algorithm, which is
/// asked about the key when the service is built so that the secret is refused
/// there and not on the first token request.
#[rstest]
#[case::empty("HS256", 0)]
#[case::hs256("HS256", 31)]
#[case::hs384("HS384", 47)]
#[case::hs512("HS512", 63)]
fn testRejectsASecretTheAlgorithmRefusesToBeKeyedWith(
    #[case] algorithm: &str,
    #[case] length: usize,
) {
    let e = ClientSecretJwt::new(&"s".repeat(length), algorithm, 60, None, None)
        .err()
        .unwrap();

    assert!(e.is_a("InvalidArgumentException"), "{e:?}");
    assert!(
        e.message.contains(&format!("The OAuth2 client secret cannot key a \"client_secret_jwt\" assertion signed with \"{algorithm}\", which rejected it")),
        "{e:?}"
    );
}

#[rstest]
#[case::hs256("HS256", 32)]
#[case::hs384("HS384", 48)]
#[case::hs512("HS512", 64)]
fn testAcceptsASecretAsLongAsTheDigest(#[case] algorithm: &str, #[case] length: usize) {
    let authentication =
        ClientSecretJwt::new(&"s".repeat(length), algorithm, 60, None, None).unwrap();

    assert_eq!(
        php_array!["alg" => algorithm],
        decode_header(&create_assertion(&authentication))
    );
}

#[rstest]
fn testRejectsALifetimeThatIsNotPositive() {
    let e = ClientSecretJwt::new(CLIENT_SECRET, "HS256", -1, None, None)
        .err()
        .unwrap();

    assert!(e.is_a("InvalidArgumentException"), "{e:?}");
    assert_eq!(
        "The lifetime of an OAuth2 client assertion must be a positive number of seconds, got -1.",
        e.message
    );
}

#[rstest]
fn testReportsItsMethod() {
    assert_eq!(
        "client_secret_jwt",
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
