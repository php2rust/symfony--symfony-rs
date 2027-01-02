//! `Tests\Authenticator\Oidc\OidcTokenRefresherTest`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/Oidc/OidcTokenRefresherTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_http::access_token::oidc::jose::base64url_encode;
use php2rs_rustfony_security_http::authenticator::oidc::oidc_signature_verifier::OidcSignatureVerifierOptions;
use php2rs_rustfony_security_http::authenticator::oidc::{
    OidcClient, OidcIdToken, OidcSignatureVerifier, OidcTokenRefresher,
};
use php2rs_rustfony_security_http::authenticator::token::PostAuthenticationToken;
use php2rs_rustfony_security_http::exception::OIDC_INVALID_GRANT_EXCEPTION;
use php2rs_rustfony_security_http::oauth2::client_authentication::ClientSecretPost;
use php2rs_rustfony_security_http::oidc::OidcDiscovery;
use rstest::rstest;
use symfony_cache::ArrayAdapter;
use symfony_http_client::mock_http_client::MockHttpClient;
use symfony_http_client::response::mock_response::MockResponse;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::user::InMemoryUser;

use crate::oidc_support::{
    Recorder, client, ec_jwk, es256, fake_jws, json, json_response, jwks_response, merge,
    mock_clock, provider_discovery, published_jwk, shared, sign, string_at, timestamp,
};

const NOW: &str = "2026-09-06 12:00:00";
const ID_TOKEN: &str = "oidc_id_token";
const SID: &str = "oidc_sid";
const ACCESS_TOKEN: &str = "oauth2_access_token";
const REFRESH_TOKEN: &str = "oauth2_refresh_token";
const EXPIRES_AT: &str = "oauth2_access_token_expires_at";

fn create_discovery() -> Arc<OidcDiscovery> {
    provider_discovery(php_array![
        "issuer" => "https://provider.example.com",
        "token_endpoint" => "https://provider.example.com/token",
        "jwks_uri" => "https://provider.example.com/jwks",
    ])
}

/// A refresher that sends its requests with this client.
pub(crate) fn create_refresher_over(http_client: &Arc<MockHttpClient>) -> OidcTokenRefresher {
    let discovery = create_discovery();
    let client_authentication = ClientSecretPost::new("test-client-secret").unwrap();
    let client = OidcClient::new(
        shared(http_client),
        Arc::clone(&discovery),
        "test-client-id",
        Arc::new(client_authentication),
        PhpArray::new(),
        None,
    );

    OidcTokenRefresher::new(
        Arc::new(client),
        discovery,
        Arc::new(OidcIdToken::new(mock_clock(NOW).unwrap(), 0)),
        "test-client-id",
    )
    .with_leeway(30)
    .with_clock(mock_clock(NOW))
}

/// The token endpoint answers `$response`.
fn create_refresher(response: PhpArray) -> OidcTokenRefresher {
    create_refresher_over(&client(vec![json_response(response)], None))
}

/// The token endpoint gives a new access token and nothing else.
fn access_token_refresher() -> OidcTokenRefresher {
    create_refresher(php_array!["access_token" => "access-456"])
}

/// The token endpoint gives a new access token and this ID token.
fn id_token_refresher(id_token: &str) -> OidcTokenRefresher {
    create_refresher(php_array!["access_token" => "access-456", "id_token" => id_token])
}

/// A client for which each request fails the test.
fn never_requested() -> Arc<MockHttpClient> {
    Recorder::default().client(None, |_| panic!("The token endpoint must not be called."))
}

pub(crate) fn create_token(attributes: &PhpArray) -> TokenRef {
    let user = InMemoryUser::new(Some("user-42"), None, Vec::new(), true).unwrap();
    let token = PostAuthenticationToken::new(Arc::new(user), "main", vec!["ROLE_USER".to_owned()])
        .unwrap()
        .into_ref();
    let defaults = php_array![
        ID_TOKEN => build_id_token(&PhpArray::new()),
        ACCESS_TOKEN => "access-123",
        REFRESH_TOKEN => "refresh-123",
        EXPIRES_AT => timestamp(NOW) - 1,
    ];
    token.set_attributes(merge(&defaults, attributes)).unwrap();
    token
}

/// `createToken()`, whose access token expires at this offset from now.
fn token_expiring_in(seconds: i64) -> TokenRef {
    create_token(&php_array![EXPIRES_AT => timestamp(NOW) + seconds])
}

fn default_token() -> TokenRef {
    create_token(&PhpArray::new())
}

fn assert_attribute(expected: impl Into<Value>, token: &TokenRef, name: &str) {
    assert_eq!(expected.into(), token.get_attribute(name).unwrap());
}

fn assert_rejected(refresher: &OidcTokenRefresher, token: &TokenRef, message: &str) -> Error {
    let e = refresher.refresh(token).unwrap_err();

    assert!(e.is_authentication_exception(), "{e:?}");
    assert!(e.message.contains(message), "{e:?}");
    e
}

fn build_id_token_claims(extra_claims: &PhpArray) -> PhpArray {
    let now = timestamp(NOW);
    merge(
        &php_array![
            "iss" => "https://provider.example.com",
            "aud" => "test-client-id",
            "sub" => "user-42",
            "exp" => now + 3600,
            "iat" => now,
        ],
        extra_claims,
    )
}

fn build_id_token(extra_claims: &PhpArray) -> String {
    fake_jws(
        &php_array!["alg" => "RS256", "typ" => "JWT"],
        &build_id_token_claims(extra_claims),
        "fake-signature",
    )
}

fn build_signed_id_token() -> String {
    sign(
        &json(&build_id_token_claims(&PhpArray::new())),
        php_array!["alg" => "ES256", "kid" => "signing-key"],
        &ec_jwk(),
        es256(),
    )
}

fn build_forged_id_token() -> String {
    let token = build_signed_id_token();
    let (unsigned, _) = token.rsplit_once('.').unwrap();

    format!("{unsigned}.{}", base64url_encode(b"forged-signature"))
}

fn create_signature_verifier() -> Option<Arc<OidcSignatureVerifier>> {
    signature_verifier_over(jwks_response(php_array![published_jwk()]))
}

/// `createSignatureVerifier($jwksResponse)`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the constructors take an optional argument"
)]
fn signature_verifier_over(jwks: Arc<MockResponse>) -> Option<Arc<OidcSignatureVerifier>> {
    Some(Arc::new(OidcSignatureVerifier::new(
        create_discovery(),
        Arc::new(ArrayAdapter::default()),
        shared(&client(vec![jwks], None)),
        OidcSignatureVerifierOptions {
            algorithms: vec!["ES256".to_owned()],
            clock: mock_clock(NOW),
            ..OidcSignatureVerifierOptions::default()
        },
    )))
}

#[rstest]
fn testRefreshIfNeededLeavesAValidAccessTokenAlone() {
    let token = token_expiring_in(300);

    assert!(!access_token_refresher().refresh_if_needed(&token).unwrap());
    assert_attribute("access-123", &token, ACCESS_TOKEN);
}

#[rstest]
fn testRefreshIfNeededDoesNothingWithoutARefreshToken() {
    let token = create_token(&php_array![REFRESH_TOKEN => Value::Null]);

    assert!(!access_token_refresher().refresh_if_needed(&token).unwrap());
    assert_attribute("access-123", &token, ACCESS_TOKEN);
}

/// RFC 6749 Section 5.1 makes `expires_in` optional: nothing then says the
/// access token went stale, so renewing it on every request would be the only
/// alternative.
#[rstest]
fn testRefreshIfNeededDoesNothingWithoutAKnownExpiry() {
    let token = create_token(&php_array![EXPIRES_AT => Value::Null]);

    assert!(!access_token_refresher().refresh_if_needed(&token).unwrap());
    assert_attribute("access-123", &token, ACCESS_TOKEN);
}

/// The access token is handed to a downstream call, which must not receive one
/// expiring while it is in flight.
#[rstest]
fn testRefreshIfNeededRenewsWithinTheLeeway() {
    let refresher =
        create_refresher(php_array!["access_token" => "access-456", "expires_in" => 300]);
    let token = token_expiring_in(29);

    assert!(refresher.refresh_if_needed(&token).unwrap());
    assert_attribute("access-456", &token, ACCESS_TOKEN);
    assert_attribute(timestamp(NOW) + 300, &token, EXPIRES_AT);
}

#[rstest]
fn testRefreshIfNeededReadsTheTimeWithoutAClock() {
    let _clock = php2rs_compatibility_tools::value::clock::mock(timestamp(NOW));
    let refresher =
        create_refresher(php_array!["access_token" => "access-456", "expires_in" => 300])
            .with_clock(None);
    let token = token_expiring_in(29);

    assert!(refresher.refresh_if_needed(&token).unwrap());
    assert_attribute(timestamp(NOW) + 300, &token, EXPIRES_AT);
}

#[rstest]
fn testRefreshStoresARotatedRefreshToken() {
    let recorder = Recorder::default();
    let http_client = recorder.client(None, |_| {
        json_response(php_array![
            "access_token" => "access-456",
            "refresh_token" => "refresh-456",
            "expires_in" => 300,
        ])
    });
    let token = default_token();

    create_refresher_over(&http_client).refresh(&token).unwrap();

    assert_eq!(
        "refresh-123",
        string_at(&recorder.requests()[0].body(), "refresh_token")
    );
    assert_attribute("refresh-456", &token, REFRESH_TOKEN);
}

/// RFC 6749 Section 6: issuing a new refresh token is a MAY, and the previous
/// one stays usable until the provider replaces it.
#[rstest]
fn testRefreshKeepsThePreviousRefreshTokenWhenTheProviderRotatesNone() {
    let token = default_token();

    create_refresher(php_array!["access_token" => "access-456", "expires_in" => 300])
        .refresh(&token)
        .unwrap();

    assert_attribute("refresh-123", &token, REFRESH_TOKEN);
}

#[rstest]
fn testRefreshClearsTheExpiryWhenTheProviderReportsNone() {
    let token = token_expiring_in(-1);

    access_token_refresher().refresh(&token).unwrap();

    assert_attribute("access-456", &token, ACCESS_TOKEN);
    assert_attribute(Value::Null, &token, EXPIRES_AT);
}

#[rstest]
fn testRefreshStoresARefreshedIdToken() {
    let refreshed = build_id_token(&php_array!["refreshed" => true]);
    let token = default_token();

    id_token_refresher(&refreshed).refresh(&token).unwrap();

    assert_attribute(refreshed, &token, ID_TOKEN);
}

#[rstest]
fn testRefreshKeepsThePreviousIdTokenWhenTheProviderReturnsNone() {
    let token = default_token();
    let previous = token.get_attribute(ID_TOKEN).unwrap();

    access_token_refresher().refresh(&token).unwrap();

    assert_attribute(previous, &token, ID_TOKEN);
}

#[rstest]
fn testRefreshStoresTheSidOfARefreshedIdToken() {
    let token = create_token(&php_array![SID => "session-42"]);

    id_token_refresher(&build_id_token(&php_array!["sid" => "session-43"]))
        .refresh(&token)
        .unwrap();

    assert_attribute("session-43", &token, SID);
}

#[rstest]
fn testRefreshKeepsThePreviousSidWhenTheRefreshedIdTokenCarriesNone() {
    let token = create_token(&php_array![SID => "session-42"]);

    id_token_refresher(&build_id_token(&PhpArray::new()))
        .refresh(&token)
        .unwrap();

    assert_attribute("session-42", &token, SID);
}

/// OIDC Core 1.0 Section 12.2: the refreshed ID token describes the very same
/// authentication, so a different "sub" would silently switch the logged-in
/// user.
#[rstest]
fn testRefreshRejectsARefreshedIdTokenOfAnotherSubject() {
    assert_rejected(
        &id_token_refresher(&build_id_token(&php_array!["sub" => "user-99"])),
        &default_token(),
        "The \"sub\" claim of the refreshed ID token does not match",
    );
}

/// Without the original ID token there is nothing to bind the refreshed one
/// to.
///
/// Nothing then says it still describes the user this security token
/// authenticated.
#[rstest]
fn testRefreshRejectsARefreshedIdTokenWithNothingToBindItTo() {
    assert_rejected(
        &id_token_refresher(&build_id_token(&PhpArray::new())),
        &create_token(&php_array![ID_TOKEN => Value::Null]),
        "carries no OIDC ID token to compare the refreshed one against",
    );
}

#[rstest]
fn testRefreshRejectsARefreshedIdTokenOfAnotherIssuer() {
    let id_token = build_id_token(&php_array!["iss" => "https://evil.example.com"]);

    assert_rejected(
        &id_token_refresher(&id_token),
        &default_token(),
        "Invalid ID token",
    );
}

#[rstest]
fn testRefreshDoesNotStoreAnythingWhenTheRefreshedIdTokenIsRejected() {
    let refresher = create_refresher(php_array![
        "access_token" => "access-456",
        "refresh_token" => "refresh-456",
        "id_token" => build_id_token(&php_array!["sub" => "user-99"]),
    ]);
    let token = default_token();

    assert_rejected(&refresher, &token, "");

    assert_attribute("access-123", &token, ACCESS_TOKEN);
    assert_attribute("refresh-123", &token, REFRESH_TOKEN);
}

#[rstest]
fn testRefreshStoresARotatedRefreshTokenWhenTheKeysOfTheProviderCannotBeFetched() {
    let refresher = create_refresher(php_array![
        "access_token" => "access-456",
        "refresh_token" => "refresh-456",
        "id_token" => build_signed_id_token(),
    ])
    .with_signature_verifier(signature_verifier_over(MockResponse::new(
        "",
        php_array!["error" => "Network unreachable"],
    )));
    let token = default_token();
    let id_token = token.get_attribute(ID_TOKEN).unwrap();

    assert_rejected(&refresher, &token, "Network unreachable");

    assert_attribute("refresh-456", &token, REFRESH_TOKEN);
    assert_attribute("access-123", &token, ACCESS_TOKEN);
    assert_attribute(id_token, &token, ID_TOKEN);
}

#[rstest]
fn testRefreshVerifiesTheSignatureOfARefreshedIdToken() {
    let refresher = id_token_refresher(&build_forged_id_token())
        .with_signature_verifier(create_signature_verifier());

    assert_rejected(&refresher, &default_token(), "signature");
}

#[rstest]
fn testRefreshAcceptsASignedRefreshedIdToken() {
    let refreshed = build_signed_id_token();
    let token = default_token();

    id_token_refresher(&refreshed)
        .with_signature_verifier(create_signature_verifier())
        .refresh(&token)
        .unwrap();

    assert_attribute(refreshed, &token, ID_TOKEN);
}

#[rstest]
fn testRefreshThrowsWithoutARefreshToken() {
    assert_rejected(
        &access_token_refresher(),
        &create_token(&php_array![REFRESH_TOKEN => Value::Null]),
        "carries no OIDC refresh token",
    );
}

#[rstest]
fn testRefreshRejectsAResponseWithoutAnAccessToken() {
    assert_rejected(
        &create_refresher(php_array!["token_type" => "Bearer"]),
        &default_token(),
        "does not contain a valid \"access_token\"",
    );
}

#[rstest]
fn testRefreshIfNeededIgnoresTheTokenOfAnotherFirewall() {
    let http_client = never_requested();
    let refresher = create_refresher_over(&http_client).with_firewall_name(Some("admin"));
    let token = default_token();

    assert!(!refresher.refresh_if_needed(&token).unwrap());
    assert_eq!(0, http_client.get_requests_count());
    assert_attribute("access-123", &token, ACCESS_TOKEN);
}

#[rstest]
fn testRefreshRejectsTheTokenOfAnotherFirewall() {
    let http_client = never_requested();
    let refresher = create_refresher_over(&http_client).with_firewall_name(Some("admin"));

    let e = assert_rejected(&refresher, &default_token(), "\"main\" firewall");

    assert!(!e.is_a(OIDC_INVALID_GRANT_EXCEPTION), "{e:?}");
    assert_eq!(0, http_client.get_requests_count());
}

#[rstest]
fn testRefreshIfNeededRenewsTheTokenOfItsFirewall() {
    let refresher =
        create_refresher(php_array!["access_token" => "access-456", "expires_in" => 300])
            .with_firewall_name(Some("main"));
    let token = default_token();

    assert!(refresher.refresh_if_needed(&token).unwrap());
    assert_attribute("access-456", &token, ACCESS_TOKEN);
}
