//! `Tests\OAuth2\Dpop\DpopProofFactoryTest`.
//!
//! Upstream: symfony/security-http Tests/OAuth2/Dpop/DpopProofFactoryTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_security_http::access_token::oidc::jose::{Es256, Jwk, base64url_encode};
use php2rs_rustfony_security_http::oauth2::dpop::DpopProofFactory;
use rstest::rstest;
use sha2::{Digest, Sha256};

use crate::oidc_support::{
    array_at, at, decode_header, decode_payload, ec_jwk, merge, mock_clock, public_key, string_at,
    timestamp, verifies,
};

const TOKEN_URL: &str = "https://provider.example.com/token";

fn create_factory() -> DpopProofFactory {
    DpopProofFactory::new(ec_jwk(), "ES256", mock_clock("2026-09-23 10:00:00")).unwrap()
}

/// A proof of the request that asks for a token.
fn token_proof() -> String {
    create_factory()
        .create_proof("POST", TOKEN_URL, None, None)
        .unwrap()
}

fn assert_not_created(key: PhpArray, algorithm: &str, message: &str) {
    let e = DpopProofFactory::new(Jwk::new(key).unwrap(), algorithm, None)
        .err()
        .unwrap();

    assert!(e.is_a("InvalidArgumentException"), "{e:?}");
    assert_eq!(message, e.message);
}

/// RFC 9449, Section 4.2: a proof says which request it was made for.
#[rstest]
fn testNamesTheMethodAndTheUrlOfTheRequest() {
    let proof = create_factory()
        .create_proof("post", TOKEN_URL, None, None)
        .unwrap();

    let claims = decode_payload(&proof);
    assert_eq!("POST", string_at(&claims, "htm"));
    assert_eq!(TOKEN_URL, string_at(&claims, "htu"));
    assert_eq!(
        Value::from(timestamp("2026-09-23 10:00:00 UTC")),
        at(&claims, "iat")
    );
    assert_ne!("", string_at(&claims, "jti"));
}

#[rstest]
fn testDatesTheProofWithTheCurrentTimeWithoutAClock() {
    let now = timestamp("2026-09-23 10:00:00 UTC");
    let _clock = php2rs_compatibility_tools::value::clock::mock(now);

    let proof = DpopProofFactory::new(ec_jwk(), "ES256", None)
        .unwrap()
        .create_proof("POST", TOKEN_URL, None, None)
        .unwrap();

    assert_eq!(Value::from(now), at(&decode_payload(&proof), "iat"));
}

/// The "htu" is the endpoint, not the parameters sent to it.
#[rstest]
#[case::query("https://provider.example.com/userinfo?schema=openid")]
#[case::fragment("https://provider.example.com/userinfo#section")]
#[case::both("https://provider.example.com/userinfo?schema=openid#section")]
#[case::neither("https://provider.example.com/userinfo")]
fn testLeavesTheQueryAndTheFragmentOutOfTheUrl(#[case] url: &str) {
    let proof = create_factory()
        .create_proof("GET", url, None, None)
        .unwrap();

    assert_eq!(
        "https://provider.example.com/userinfo",
        string_at(&decode_payload(&proof), "htu")
    );
}

/// The header carries the public key, which is how the provider learns it.
///
/// Nothing is registered for a `DPoP` key, so a private parameter leaking into
/// the header would hand the key to whoever reads the proof.
#[rstest]
fn testCarriesThePublicKeyAndNeverThePrivateOne() {
    let proof = token_proof();

    let header = decode_header(&proof);
    assert_eq!("dpop+jwt", string_at(&header, "typ"));
    assert_eq!("ES256", string_at(&header, "alg"));
    let jwk = array_at(&header, "jwk");
    assert!(!jwk.contains_key(&Key::from("d")));
    assert_eq!(string_at(ec_jwk().all(), "x"), string_at(&jwk, "x"));
    assert!(!proof.contains(&string_at(ec_jwk().all(), "d")));
}

#[rstest]
fn testCarriesNoOtherMemberOfTheKey() {
    // "oth" holds the other primes of a multi-prime RSA key (RFC 7518,
    // Section 6.3.2.7) and "toPublic()" keeps it, like any member it does
    // not know.
    let key = merge(
        ec_jwk().all(),
        &php_array![
            "kid" => "key-1",
            "oth" => php_array![php_array!["r" => "AQAB", "d" => "AQAB", "t" => "AQAB"]],
            "x-secret" => "hidden",
        ],
    );
    let proof = DpopProofFactory::new(
        Jwk::new(key).unwrap(),
        "ES256",
        mock_clock("2026-09-23 10:00:00"),
    )
    .unwrap()
    .create_proof("POST", TOKEN_URL, None, None)
    .unwrap();

    let mut jwk = array_at(&decode_header(&proof), "jwk");
    jwk.ksort();
    let mut expected = public_key(&ec_jwk(), &PhpArray::new());
    expected.ksort();
    assert_eq!(expected, jwk);
}

#[rstest]
fn testSignsTheProofWithThePrivateKey() {
    assert!(verifies(&Es256, &ec_jwk(), &token_proof()));
}

/// Section 4.2: "ath" ties the proof to the very token the request presents.
#[rstest]
fn testNamesTheDigestOfTheAccessTokenWhenOneIsPresented() {
    let proof = create_factory()
        .create_proof(
            "GET",
            "https://provider.example.com/userinfo",
            Some("an-access-token"),
            None,
        )
        .unwrap();

    assert_eq!(
        base64url_encode(&Sha256::digest("an-access-token")),
        string_at(&decode_payload(&proof), "ath")
    );
    assert!(!proof.contains("an-access-token"));
}

#[rstest]
fn testCarriesNoDigestWhenNoAccessTokenIsPresented() {
    assert!(!decode_payload(&token_proof()).contains_key(&Key::from("ath")));
}

#[rstest]
fn testCarriesTheNonceTheProviderNamed() {
    let proof = create_factory()
        .create_proof("POST", TOKEN_URL, None, Some("a-nonce-of-the-provider"))
        .unwrap();

    assert_eq!(
        "a-nonce-of-the-provider",
        string_at(&decode_payload(&proof), "nonce")
    );
}

#[rstest]
fn testEachProofIsSingleUse() {
    let factory = create_factory();
    let jti = || {
        let proof = factory.create_proof("POST", TOKEN_URL, None, None).unwrap();
        string_at(&decode_payload(&proof), "jti")
    };

    assert_ne!(jti(), jti());
}

/// RFC 7638, Section 3: the thumbprint names the key without carrying it.
#[rstest]
fn testReportsTheThumbprintOfItsKey() {
    let thumbprint = create_factory().get_key_thumbprint().unwrap();

    assert_eq!(ec_jwk().thumbprint().unwrap(), thumbprint);
    assert_ne!("", thumbprint);
}

/// RFC 9449, Section 4.2 excludes symmetric algorithms.
///
/// A shared secret proves possession to whoever shares it, so the provider
/// would learn nothing from a proof signed with one.
#[rstest]
fn testRejectsAMacAlgorithm() {
    assert_not_created(
        ec_jwk().all().clone(),
        "HS256",
        "The \"HS256\" algorithm cannot sign a DPoP proof. Use one of \"RS256\", \"RS384\", \"RS512\", \"ES256\", \"ES384\", \"ES512\", \"PS256\", \"PS384\", \"PS512\".",
    );
}

#[rstest]
fn testRejectsAPublicKey() {
    assert_not_created(
        public_key(&ec_jwk(), &PhpArray::new()),
        "ES256",
        "A DPoP proof must be signed with the private key of the client, and the given JWK has no \"d\" parameter: it is the public key.",
    );
}

/// The key is read against the algorithm before anything is signed.
///
/// The first proof is signed on the callback of a user who has already logged
/// in at the provider, so a key the algorithm cannot use is refused on the
/// first request the firewall handles rather than on that callback.
#[rstest]
fn testRejectsAKeyOfTheWrongType() {
    assert_not_created(
        php_array!["kty" => "RSA", "n" => "xGkQ", "e" => "AQAB", "d" => "Vh6-Q"],
        "ES256",
        "The \"ES256\" algorithm signs with a key of the \"EC\" type, and the given JWK is of the \"RSA\" type.",
    );
}

#[rstest]
fn testRejectsASymmetricKeyForWhatItIs() {
    assert_not_created(
        php_array!["kty" => "oct", "k" => "c2VjcmV0"],
        "ES256",
        "The \"ES256\" algorithm signs with a key of the \"EC\" type, and the given JWK is of the \"oct\" type.",
    );
}

/// RFC 7518, Section 3.4 names a curve per algorithm, and
/// "web-token/jwt-library" only checks that an EC key carries one: a P-384
/// key would otherwise sign something that is not a valid ES256 signature.
#[rstest]
fn testRejectsAKeyOnTheWrongCurve() {
    assert_not_created(
        merge(ec_jwk().all(), &php_array!["crv" => "P-384"]),
        "ES256",
        "The \"ES256\" algorithm signs with a key on the \"P-256\" curve (RFC 7518, Section 3.4), and the given JWK is on the \"P-384\" curve.",
    );
}

/// An RSA key signs under any of the RSA algorithms, which name no curve.
#[rstest]
fn testAcceptsAnRsaKeyUnderAnRsaAlgorithm() {
    let rsa_key = Jwk::new(php_array![
        "kty" => "RSA", "n" => "xGkQ", "e" => "AQAB", "d" => "Vh6-Q",
    ])
    .unwrap();

    let factory = DpopProofFactory::new(rsa_key.clone(), "PS256", None).unwrap();

    assert_eq!(
        rsa_key.thumbprint().unwrap(),
        factory.get_key_thumbprint().unwrap()
    );
}
