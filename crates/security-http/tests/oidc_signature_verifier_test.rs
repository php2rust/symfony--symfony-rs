//! `Tests\Authenticator\Oidc\OidcSignatureVerifierTest`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/Oidc/OidcSignatureVerifierTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_http::access_token::oidc::jose::base64url_encode;
use php2rs_rustfony_security_http::access_token::oidc::oidc_token_handler::DiscoveryCache;
use php2rs_rustfony_security_http::authenticator::oidc::OidcSignatureVerifier;
use php2rs_rustfony_security_http::authenticator::oidc::oidc_signature_verifier::OidcSignatureVerifierOptions;
use rstest::rstest;
use symfony_cache::ArrayAdapter;
use symfony_clock::{MockClock, PsrClockInterface};
use symfony_http_client::mock_http_client::MockHttpClient;
use symfony_http_client::response::mock_response::MockResponse;
use symfony_security_core::Error;

use crate::oidc_support::{
    Recorder, StubCache, client, ec_jwk, es256, foreign_ec_jwk, json, json_response_with,
    jwks_response, merge, mock_clock, provider_discovery, public_key, published_jwk, shared, sign,
    without,
};

const NO_SIGNING_KEY: &str =
    "The OIDC provider published no signing key usable to verify the ID token signature.";
const INVALID_SIGNATURE: &str = "The ID token signature is invalid.";

/// Another key pair entirely: a signature made with the key of the provider
/// cannot be verified with it.
fn foreign_jwk() -> PhpArray {
    public_key(
        &foreign_ec_jwk(),
        &php_array!["kid" => "foreign-key", "use" => "sig", "alg" => "ES256"],
    )
}

/// The key of the provider, under another "kid".
fn rotated_jwk() -> PhpArray {
    merge(&published_jwk(), &php_array!["kid" => "rotated-key"])
}

fn configuration() -> PhpArray {
    php_array![
        "issuer" => "https://provider.example.com",
        "jwks_uri" => "https://provider.example.com/jwks",
    ]
}

/// The arguments of `createVerifier()`.
struct Arguments {
    http_client: Arc<MockHttpClient>,
    algorithms: Vec<&'static str>,
    configuration: PhpArray,
    clock: Option<Arc<dyn PsrClockInterface>>,
    jwks_cache: Arc<dyn DiscoveryCache>,
    enforce_key_usage_verification: bool,
}

impl Default for Arguments {
    fn default() -> Self {
        Self::publishing(vec![php_array![published_jwk()]])
    }
}

impl Arguments {
    /// The provider publishes these key sets, in turn.
    fn publishing(jwks: Vec<PhpArray>) -> Self {
        Self::requesting(client(jwks.into_iter().map(jwks_response).collect(), None))
    }

    /// The keys come from this client.
    fn requesting(http_client: Arc<MockHttpClient>) -> Self {
        Self {
            http_client,
            algorithms: vec!["ES256"],
            configuration: configuration(),
            clock: None,
            jwks_cache: Arc::new(ArrayAdapter::default()),
            enforce_key_usage_verification: true,
        }
    }

    fn create(self) -> OidcSignatureVerifier {
        OidcSignatureVerifier::new(
            provider_discovery(self.configuration),
            self.jwks_cache,
            shared(&self.http_client),
            OidcSignatureVerifierOptions {
                algorithms: self.algorithms.into_iter().map(str::to_owned).collect(),
                jwks_cache_ttl: 3600,
                enforce_key_usage_verification: self.enforce_key_usage_verification,
                clock: self.clock,
            },
        )
    }
}

fn create_verifier() -> OidcSignatureVerifier {
    Arguments::default().create()
}

/// A client for which each request fails the test.
fn never_requested() -> Arc<MockHttpClient> {
    Recorder::default().client(None, |request| panic!("not expected: {request:?}"))
}

/// The first request gives the key set, the next ones a 503.
fn failing_after_first_jwks(recorder: &Recorder) -> Arc<MockHttpClient> {
    let requests = recorder.clone();
    recorder.client(None, move |_| {
        if requests.requests().len() == 1 {
            jwks_response(php_array![published_jwk()])
        } else {
            MockResponse::new("", php_array!["http_code" => 503])
        }
    })
}

fn build_jws(payload: &str, kid: impl Into<Value>) -> String {
    sign(
        payload,
        php_array!["alg" => "ES256", "kid" => kid.into()],
        &ec_jwk(),
        es256(),
    )
}

fn user_42() -> PhpArray {
    php_array!["sub" => "user-42"]
}

/// A token of "user-42" that announces `$kid`.
fn token_of(kid: &str) -> String {
    build_jws(&json(&user_42()), kid)
}

fn token() -> String {
    token_of("signing-key")
}

fn assert_verified(verifier: &OidcSignatureVerifier, token: &str) {
    assert_eq!(user_42(), verifier.verify(token).unwrap());
}

fn assert_rejected(verifier: &OidcSignatureVerifier, token: &str, message: &str) -> Error {
    let e = verifier.verify(token).unwrap_err();

    assert!(e.is_authentication_exception(), "{e:?}");
    assert!(e.message.contains(message), "{e:?}");
    e
}

/// Verifies a token announcing a "kid" the provider does publish.
///
/// The JWKS then ends up cached without any rotation refetch being attempted.
fn warm_the_jwks_cache(verifier: &OidcSignatureVerifier) {
    assert_rejected(verifier, &token_of("foreign-key"), "");
}

fn new_clock() -> Arc<MockClock> {
    Arc::new(MockClock::new("now", None).unwrap())
}

#[rstest]
fn testVerifyReturnsTheClaimsOfAValidlySignedToken() {
    let claims = php_array![
        "iss" => "https://provider.example.com",
        "sub" => "user-42",
        "email" => "test@example.com",
    ];
    let token = build_jws(&json(&claims), "signing-key");

    assert_eq!(claims, create_verifier().verify(&token).unwrap());
}

/// A valid JWS structure, whose signature comes from another payload.
#[rstest]
fn testVerifyRejectsATamperedSignature() {
    let token = token();
    let (unsigned, _) = token.rsplit_once('.').unwrap();
    let foreign = build_jws(&json(&php_array!["sub" => "someone-else"]), "signing-key");
    let (_, foreign_signature) = foreign.rsplit_once('.').unwrap();

    assert_rejected(
        &create_verifier(),
        &format!("{unsigned}.{foreign_signature}"),
        INVALID_SIGNATURE,
    );
}

#[rstest]
fn testVerifyRejectsAnEmptySignature() {
    let token = token();
    let (unsigned, _) = token.rsplit_once('.').unwrap();

    assert_rejected(
        &create_verifier(),
        &format!("{unsigned}."),
        INVALID_SIGNATURE,
    );
}

/// The "alg" header is rejected before the provider keys are even requested.
/// The token is the "alg": "none" token of RFC 7519, Section 6: a JWS with no
/// signature at all.
#[rstest]
fn testVerifyRejectsAnUnsignedToken() {
    let claims = php_array!["sub" => "admin", "roles" => php_array!["ROLE_ADMIN"]];
    let token = format!(
        "{}.{}.",
        base64url_encode(b"{\"alg\":\"none\"}"),
        base64url_encode(json(&claims).as_bytes())
    );

    assert_rejected(
        &Arguments::requesting(never_requested()).create(),
        &token,
        "The ID token is not signed with any of the expected algorithms (\"ES256\").",
    );
}

#[rstest]
fn testVerifyRejectsATokenWithoutAnyAlgorithm() {
    let token = [
        &b"{\"typ\":\"JWT\"}"[..],
        b"{\"sub\":\"user-42\"}",
        b"signature",
    ]
    .map(base64url_encode)
    .join(".");

    assert_rejected(
        &create_verifier(),
        &token,
        "The ID token is not signed with any of the expected algorithms (\"ES256\").",
    );
}

/// The token is properly signed, but with an algorithm the provider is not
/// configured for.
#[rstest]
fn testVerifyRejectsAnAlgorithmOutsideTheAllowlist() {
    let verifier = Arguments {
        algorithms: vec!["RS256", "PS256"],
        ..Arguments::default()
    }
    .create();

    assert_rejected(
        &verifier,
        &token(),
        "The ID token is not signed with any of the expected algorithms (\"RS256\", \"PS256\").",
    );
}

/// An HMAC algorithm is never supported, so the public keys of the provider
/// can never be turned into the shared secret of an "HS256" token (key
/// confusion).
#[rstest]
fn testVerifyRejectsAnHmacAlgorithm() {
    let e = Arguments {
        algorithms: vec!["HS256"],
        ..Arguments::default()
    }
    .create()
    .verify(&token())
    .unwrap_err();

    assert!(e.is_a("LogicException"), "{e:?}");
    assert_eq!(
        "Unsupported OIDC ID token signature algorithm \"HS256\". Supported algorithms are: \"RS256\", \"RS384\", \"RS512\", \"ES256\", \"ES384\", \"ES512\", \"PS256\", \"PS384\", \"PS512\".",
        e.message
    );
}

#[rstest]
fn testVerifyRejectsATokenThatIsNotAJws() {
    assert_rejected(&create_verifier(), "not-a-jwt", "Invalid ID token format.");
}

/// The provider publishes a valid key, under the "kid" the token announces,
/// but not the one it was signed with.
#[rstest]
fn testVerifyRejectsAnUnknownSigningKey() {
    let key = merge(&foreign_jwk(), &php_array!["kid" => "signing-key"]);

    assert_rejected(
        &Arguments::publishing(vec![php_array![key]]).create(),
        &token(),
        INVALID_SIGNATURE,
    );
}

/// The only key the provider publishes is scoped to encryption.
#[rstest]
fn testVerifyFailsWhenTheProviderPublishesNoUsableKey() {
    let key = php_array!["kid" => "k", "kty" => "EC", "use" => "enc"];

    assert_rejected(
        &Arguments::publishing(vec![php_array![key]]).create(),
        &token(),
        "published no signing key",
    );
}

/// An entry without "kty" would make `JWKSet::createFromKeyData()` throw.
#[rstest]
fn testVerifyIgnoresAMalformedJwksEntryNextToTheSigningKey() {
    let malformed = php_array!["kid" => "malformed", "use" => "sig"];
    let verifier = Arguments::publishing(vec![php_array![malformed, published_jwk()]]).create();

    assert_verified(&verifier, &token());
}

/// The provider publishes its key without any usage designation, which only
/// the lax filter keeps: the strict verifier must not find it in the cache
/// entry the lax one warmed, or the strictness of one firewall would depend on
/// another.
#[rstest]
fn testVerifyDoesNotShareTheKeysCachedByALaxVerifier() {
    let cache = Arc::new(ArrayAdapter::default());
    let verifier = |enforce| {
        Arguments {
            jwks_cache: cache.clone(),
            enforce_key_usage_verification: enforce,
            ..Arguments::publishing(vec![php_array![without(&published_jwk(), "use")]])
        }
        .create()
    };

    assert_verified(&verifier(false), &token());
    assert_rejected(&verifier(true), &token(), NO_SIGNING_KEY);
}

/// The strictness marker must not be hashed together with the "`jwks_uri`: a
/// lax verifier on ".../jwks" would otherwise land on the same entry as a
/// strict one on ".../jwks#lax", and the strict firewall would read the lax
/// key set.
#[rstest]
fn testVerifyKeepsTheStrictnessOutOfTheHashedCacheKey() {
    let cache = Arc::new(ArrayAdapter::default());
    let verifier = |jwks_uri: &str, enforce| {
        Arguments {
            configuration: merge(&configuration(), &php_array!["jwks_uri" => jwks_uri]),
            jwks_cache: cache.clone(),
            enforce_key_usage_verification: enforce,
            ..Arguments::publishing(vec![php_array![without(&published_jwk(), "use")]])
        }
        .create()
    };

    assert_verified(
        &verifier("https://provider.example.com/jwks", false),
        &token(),
    );
    assert_rejected(
        &verifier("https://provider.example.com/jwks#lax", true),
        &token(),
        NO_SIGNING_KEY,
    );
}

#[rstest]
fn testVerifyRejectsATokenWhoseKidIsNotAString() {
    let kid = Value::Array(php_array!["not", "a", "string"]);

    assert_rejected(
        &create_verifier(),
        &build_jws(&json(&user_42()), kid),
        "The ID token \"kid\" header must be a string.",
    );
}

/// The JWKS carries the keys the whole verification relies on: it must never
/// be requested over a transport a MITM can rewrite.
#[rstest]
fn testVerifyRejectsAPlainHttpJwksUri() {
    let verifier = Arguments {
        configuration: merge(
            &configuration(),
            &php_array!["jwks_uri" => "http://provider.example.com/jwks"],
        ),
        ..Arguments::requesting(never_requested())
    }
    .create();

    assert_rejected(
        &verifier,
        &token(),
        "The \"jwks_uri\" announced by the OIDC provider must use HTTPS",
    );
}

#[rstest]
fn testVerifyFailsWhenTheJwksCannotBeFetched() {
    let response = json_response_with(
        php_array!["error" => "server_error"],
        php_array!["http_code" => 500],
    );

    assert_rejected(
        &Arguments::requesting(client(vec![response], None)).create(),
        &token(),
        "The OIDC provider JWKS could not be fetched",
    );
}

#[rstest]
fn testVerifyFailsWhenTheJwksIsNotValidJson() {
    let response = MockResponse::new(
        "not-json",
        php_array!["response_headers" => php_array!["content-type" => "application/json"]],
    );

    assert_rejected(
        &Arguments::requesting(client(vec![response], None)).create(),
        &token(),
        "The OIDC provider JWKS could not be fetched",
    );
}

#[rstest]
fn testVerifyFailsWhenTheProviderAnnouncesNoJwksUri() {
    let verifier = Arguments {
        configuration: without(&configuration(), "jwks_uri"),
        ..Arguments::default()
    }
    .create();

    assert_rejected(&verifier, &token(), "announces no \"jwks_uri\"");
}

#[rstest]
fn testVerifyRejectsAnInvalidPayload() {
    assert_rejected(
        &create_verifier(),
        &build_jws("not-json", "signing-key"),
        "Invalid ID token payload.",
    );
}

#[rstest]
fn testVerifyFetchesTheProviderKeysOnce() {
    let recorder = Recorder::default();
    let http_client = recorder.client(None, |_| jwks_response(php_array![published_jwk()]));
    let verifier = Arguments::requesting(http_client).create();
    let token = token();

    verifier.verify(&token).unwrap();
    verifier.verify(&token).unwrap();

    assert_eq!(1, recorder.requests().len());
}

#[rstest]
fn testVerifyCachesTheProviderKeysUntilTheirExpiresOnTheClock() {
    let cache = Arc::new(StubCache::default());
    let response = json_response_with(
        php_array!["keys" => php_array![published_jwk()]],
        php_array![
            "response_headers" => php_array!["Expires" => "Sat, 01 Jan 2000 00:10:00 GMT"],
        ],
    );
    let verifier = Arguments {
        clock: mock_clock("2000-01-01 00:00:00 UTC"),
        jwks_cache: cache.clone(),
        ..Arguments::requesting(client(vec![response], None))
    }
    .create();

    assert_verified(&verifier, &token());
    assert_eq!(vec![600], cache.expirations());
}

/// The JWKS is cached before the provider rotated its keys, the next one holds
/// the new key.
#[rstest]
fn testVerifyRefetchesTheKeysWhenTheTokenAnnouncesAnUnknownKid() {
    let clock = new_clock();
    let verifier = Arguments {
        clock: Some(clock.clone()),
        ..Arguments::publishing(vec![php_array![foreign_jwk()], php_array![rotated_jwk()]])
    }
    .create();
    warm_the_jwks_cache(&verifier);

    clock.sleep(120).unwrap();

    assert_verified(&verifier, &token_of("rotated-key"));
}

#[rstest]
fn testVerifyRefetchesTheKeysAfterTheCooldownWithoutAClock() {
    let _clock = php2rs_compatibility_tools::value::clock::mock(1_750_000_000);
    let verifier =
        Arguments::publishing(vec![php_array![foreign_jwk()], php_array![rotated_jwk()]]).create();
    warm_the_jwks_cache(&verifier);

    php2rs_compatibility_tools::value::clock::sleep(120);

    assert_verified(&verifier, &token_of("rotated-key"));
}

/// The JWKS was just fetched, so a token carrying an unknown "kid" does not
/// get to trigger another request: forged tokens cannot drive the outbound
/// traffic.
#[rstest]
fn testVerifyThrottlesTheRefetchOfTheProviderKeys() {
    let verifier = Arguments {
        clock: Some(new_clock()),
        ..Arguments::publishing(vec![php_array![foreign_jwk()], php_array![rotated_jwk()]])
    }
    .create();
    warm_the_jwks_cache(&verifier);

    assert_rejected(&verifier, &token_of("rotated-key"), INVALID_SIGNATURE);
}

#[rstest]
fn testVerifyKeepsTheCachedKeysWhenTheirRefetchFails() {
    let clock = new_clock();
    let recorder = Recorder::default();
    let verifier = Arguments {
        clock: Some(clock.clone()),
        ..Arguments::requesting(failing_after_first_jwks(&recorder))
    }
    .create();
    verifier.verify(&token()).unwrap();

    clock.sleep(61).unwrap();

    assert_verified(&verifier, &token_of("unknown-key"));
    assert_eq!(2, recorder.requests().len());
}

#[rstest]
fn testVerifyThrottlesTheRefetchOfTheProviderKeysWhenItFails() {
    let clock = new_clock();
    let recorder = Recorder::default();
    let verifier = Arguments {
        clock: Some(clock.clone()),
        ..Arguments::requesting(failing_after_first_jwks(&recorder))
    }
    .create();
    verifier.verify(&token()).unwrap();

    clock.sleep(61).unwrap();
    for i in 0..5 {
        verifier
            .verify(&token_of(&format!("unknown-key-{i}")))
            .unwrap();
    }

    assert_eq!(2, recorder.requests().len());

    clock.sleep(61).unwrap();
    verifier.verify(&token_of("unknown-key")).unwrap();

    assert_eq!(3, recorder.requests().len());
}

#[rstest]
fn testVerifyKeepsTheExpiryOfTheCachedKeysWhenTheirRefetchFails() {
    let clock = new_clock();
    let recorder = Recorder::default();
    let cache = ArrayAdapter::with_options(0, true, 0.0, 0, Some(clock.clone())).unwrap();
    let verifier = Arguments {
        clock: Some(clock.clone()),
        jwks_cache: Arc::new(cache),
        ..Arguments::requesting(failing_after_first_jwks(&recorder))
    }
    .create();
    verifier.verify(&token()).unwrap();

    clock.sleep(61).unwrap();
    verifier.verify(&token_of("unknown-key")).unwrap();
    clock.sleep(120).unwrap();
    verifier.verify(&token()).unwrap();

    assert_eq!(2, recorder.requests().len());

    clock.sleep(3600).unwrap();

    assert_rejected(
        &verifier,
        &token(),
        "The OIDC provider JWKS could not be fetched",
    );
    assert_eq!(3, recorder.requests().len());
}

#[rstest]
fn testVerifyFailsWhenTheRefetchFailsAndTheExpiryOfTheCachedKeysIsUnknown() {
    let response = MockResponse::new("", php_array!["http_code" => 503]);
    let verifier = Arguments {
        jwks_cache: StubCache::returning(
            php_array!["keys" => php_array![published_jwk()], "fetched_at" => 0],
        ),
        ..Arguments::requesting(client(vec![response], None))
    }
    .create();

    assert_rejected(
        &verifier,
        &token_of("unknown-key"),
        "The OIDC provider JWKS could not be fetched",
    );
}
