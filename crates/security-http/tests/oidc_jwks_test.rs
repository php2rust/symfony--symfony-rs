//! `Tests\Authenticator\Oidc\OidcJwksTest`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/Oidc/OidcJwksTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_http::access_token::oidc::oidc_token_handler::{
    DiscoveryCache, ExpiringItem,
};
use php2rs_rustfony_security_http::authenticator::oidc::oidc_jwks::{fetch_keys, from_response};
use rstest::rstest;
use symfony_cache::ArrayAdapter;
use symfony_http_client::contracts::{HttpClientInterface, Response};
use symfony_http_client::mock_http_client::MockHttpClient;
use symfony_http_client::response::mock_response::MockResponse;
use symfony_security_core::Error;

use crate::oidc_support::{MockItem, client, json_response, json_response_with, mock_clock};

const JWKS_URI: &str = "https://provider.example.com/jwks";

fn request(response: Arc<MockResponse>) -> Response {
    client(vec![response], None)
        .request("GET", JWKS_URI.as_bytes(), PhpArray::new())
        .unwrap()
}

fn jwks_of(keys: PhpArray) -> Response {
    request(json_response(php_array!["keys" => keys]))
}

/// An empty key set, with these response headers.
fn empty_jwks(headers: PhpArray) -> Arc<MockResponse> {
    json_response_with(
        php_array!["keys" => PhpArray::new()],
        php_array!["response_headers" => headers],
    )
}

fn signing_key() -> PhpArray {
    php_array!["kid" => "sig-key", "kty" => "EC", "use" => "sig"]
}

/// The keys of the response that a verifier keeps.
fn keys_of(response: &Response, strict: bool) -> Vec<Value> {
    from_response(response, strict, None).unwrap().0
}

/// The lifetime of an empty key set with these headers, read at `$now`.
fn ttl_of(headers: PhpArray, now: Option<&str>) -> Option<i64> {
    let clock = now.and_then(mock_clock);
    from_response(&request(empty_jwks(headers)), true, clock.as_ref())
        .unwrap()
        .1
}

/// The very filtering the "oidc" access token handler applies.
///
/// Both OIDC entry points then accept the same key material.
#[rstest]
#[case::use_sig(php_array!["use" => "sig"], true, true)]
#[case::use_enc(php_array!["use" => "enc"], false, false)]
#[case::no_usage_at_all(PhpArray::new(), false, true)]
#[case::key_ops_verify(php_array!["key_ops" => php_array!["verify"]], true, true)]
#[case::key_ops_sign(php_array!["key_ops" => php_array!["sign"]], true, true)]
#[case::key_ops_encrypt(php_array!["key_ops" => php_array!["encrypt"]], false, false)]
#[case::key_ops_encrypt_verify(
    php_array!["key_ops" => php_array!["encrypt", "verify"]],
    true,
    true
)]
fn testFromResponseKeepsTheKeysUsableForSignature(
    #[case] usage: PhpArray,
    #[case] strict: bool,
    #[case] lax: bool,
) {
    let mut jwk = php_array!["kid" => "k", "kty" => "EC"];
    jwk.union(&usage);
    let jwks = || {
        jwks_of(php_array![
            php_array!["kid" => "other", "use" => "sig"],
            jwk.clone(),
        ])
    };
    let jwk = Value::Array(jwk.clone());

    assert_eq!(strict, keys_of(&jwks(), true).contains(&jwk), "strict mode");
    assert_eq!(lax, keys_of(&jwks(), false).contains(&jwk), "lax mode");
}

/// Entries that make `JWKSet::createFromKeyData()` throw.
///
/// Those are no "kty", a "kty" that is not a non-empty string, or a "kid" that
/// is not a string. A valid key sits next to the malformed one, and is the
/// only one kept.
#[rstest]
fn testFromResponseDropsTheKeysJwkSetCannotLoad(
    #[values(
        php_array!["kid" => "k", "use" => "sig"],
        php_array!["kid" => "k", "kty" => 123, "use" => "sig"],
        php_array!["kid" => "k", "kty" => "", "use" => "sig"],
        php_array!["kid" => php_array!["not", "a", "string"], "kty" => "EC", "use" => "sig"],
    )]
    malformed_key: PhpArray,
    #[values(true, false)] strict: bool,
) {
    let response = jwks_of(php_array![malformed_key, signing_key()]);

    assert_eq!(
        vec![Value::Array(signing_key())],
        keys_of(&response, strict)
    );
}

#[rstest]
fn testFromResponseRejectsAnOversizedJwks() {
    let body = format!("{{\"keys\": [\"{}\"]}}", "a".repeat(1024 * 1024));
    let response = request(MockResponse::new(body.as_str(), PhpArray::new()));

    let e = from_response(&response, true, None).unwrap_err();

    assert!(e.is_authentication_exception(), "{e:?}");
    assert_eq!(
        "The OIDC provider JWKS exceeds the maximum size of 1 MiB.",
        e.message
    );
}

#[rstest]
fn testFromResponseIgnoresKeysThatAreNotObjects() {
    let response = jwks_of(php_array!["garbage", signing_key()]);

    assert_eq!(vec![Value::Array(signing_key())], keys_of(&response, true));
}

#[rstest]
fn testFromResponseReadsTheProviderMaxAge() {
    let response = request(json_response_with(
        php_array!["keys" => php_array![signing_key()]],
        php_array!["response_headers" => php_array!["cache-control" => "public, max-age=600"]],
    ));

    assert_eq!(
        (vec![Value::Array(signing_key())], Some(600)),
        from_response(&response, true, None).unwrap()
    );
}

#[rstest]
fn testFromResponseReturnsNullTtlWithoutCacheHeaders() {
    assert_eq!(
        (Vec::new(), None),
        from_response(&jwks_of(PhpArray::new()), true, None).unwrap()
    );
}

#[rstest]
fn testFromResponseReadsTheLifetimeOfExpiresFromDate() {
    let headers = php_array![
        "date" => "Sat, 01 Jan 2000 00:00:00 GMT",
        "expires" => "Sat, 01 Jan 2000 00:10:00 GMT",
    ];

    assert_eq!(Some(480), ttl_of(headers, Some("2000-01-01 00:02:00 UTC")));
}

#[rstest]
fn testFromResponseSubtractsTheAgeOfTheResponse() {
    let headers = php_array!["cache-control" => "max-age=600", "age" => "200"];

    assert_eq!(Some(400), ttl_of(headers, Some("2000-01-01 00:00:00 UTC")));
}

#[rstest]
fn testFromResponseReadsTheAgeOfTheResponseFromItsDate() {
    let headers = php_array![
        "date" => "Sat, 01 Jan 2000 00:00:00 GMT",
        "cache-control" => "max-age=600",
        "age" => "60",
    ];

    assert_eq!(Some(300), ttl_of(headers, Some("2000-01-01 00:05:00 UTC")));
}

#[rstest]
fn testFromResponseReturnsNullTtlWhenTheResponseIsStale() {
    let headers = php_array![
        "date" => "Sat, 01 Jan 2000 00:00:00 GMT",
        "expires" => "Sat, 01 Jan 2000 00:10:00 GMT",
    ];

    assert_eq!(None, ttl_of(headers, Some("2030-01-01 00:00:00 UTC")));
}

#[rstest]
fn testFromResponseReadsExpiresOnTheClockWithoutDate() {
    let headers = php_array!["expires" => "Sat, 01 Jan 2000 00:10:00 GMT"];

    assert_eq!(Some(600), ttl_of(headers, Some("2000-01-01 00:00:00 UTC")));
}

#[rstest]
fn testFromResponseReturnsNullTtlWhenExpiresIsNotAfterDate() {
    let headers = php_array![
        "date" => "Sat, 01 Jan 2000 00:10:00 GMT",
        "expires" => "Sat, 01 Jan 2000 00:10:00 GMT",
    ];

    assert_eq!(None, ttl_of(headers, Some("2000-01-01 00:00:00 UTC")));
}

/// `OidcJwks::fetchKeys($httpClient, $jwksUri, $item)`, with its defaults.
fn fetch(http_client: &MockHttpClient, item: &mut dyn ExpiringItem) -> Result<Vec<Value>, Error> {
    fetch_keys(http_client, JWKS_URI, item, 3600, true, None)
}

/// The keys, and the lifetimes that the cache item got.
fn fetch_from(response: Arc<MockResponse>) -> (Vec<Value>, Vec<i64>) {
    let mut item = MockItem::default();
    let keys = fetch(&client(vec![response], None), &mut item).unwrap();
    (keys, item.expires_after)
}

#[rstest]
fn testFetchKeysAppliesProviderTtlToCacheItem() {
    let response = json_response_with(
        php_array!["keys" => php_array![signing_key()]],
        php_array!["response_headers" => php_array!["cache-control" => "max-age=120"]],
    );

    assert_eq!(
        (vec![Value::Array(signing_key())], vec![120]),
        fetch_from(response)
    );
}

/// 30 days, and not the year the provider advertises.
#[rstest]
fn testFetchKeysCapsTheProviderTtl() {
    let response = empty_jwks(php_array!["cache-control" => "max-age=31536000"]);

    assert_eq!(vec![30 * 24 * 60 * 60], fetch_from(response).1);
}

#[rstest]
fn testFetchKeysFallsBackToDefaultTtl() {
    let response = json_response(php_array!["keys" => PhpArray::new()]);

    assert_eq!(vec![3600], fetch_from(response).1);
}

#[rstest]
fn testFetchKeysDoesNotFollowRedirects() {
    let response = MockResponse::new(
        "",
        php_array![
            "http_code" => 301,
            "response_headers" => php_array!["location" => "https://other.example.com/jwks"],
        ],
    );
    let mut item = MockItem::default();

    let e = fetch(&client(vec![response.clone()], None), &mut item).unwrap_err();

    assert!(e.is_authentication_exception(), "{e:?}");
    assert_eq!(Vec::<i64>::new(), item.expires_after);
    assert_eq!(
        Value::from(0),
        crate::oidc_support::at(&response.get_request_options(), "max_redirects")
    );
}

#[rstest]
fn testFetchKeysIsUsableAsACacheCallback() {
    let http_client = client(
        vec![json_response(
            php_array!["keys" => php_array![signing_key()]],
        )],
        None,
    );

    let keys = DiscoveryCache::get(&ArrayAdapter::default(), b"jwks", &mut |item, _| {
        fetch(&http_client, item)
            .map(|keys| Value::Array(PhpArray::list(keys)))
            .map_err(|e| Arc::new(e) as psr_cache::Throwable)
    })
    .unwrap();

    assert_eq!(Value::Array(php_array![signing_key()]), keys);
}
