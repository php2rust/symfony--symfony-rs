//! Port of Symfony\Component\Security\Http\Tests\AccessToken\Oidc\OidcTokenHandlerTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Tests/AccessToken/Oidc/OidcTokenHandlerTest.php

use std::sync::{Arc, Mutex};

use php_value::{Key, PhpArray, PhpObject, Value};
use psr_cache::CacheItemPoolInterface;
use psr_log::{Context, LogLevel, LoggerInterface};
use rstest::rstest;
use symfony_cache::ArrayAdapter;
use symfony_http_client::contracts::HttpClientInterface;
use symfony_http_client::mock_http_client::{FactoryItem, MockHttpClient, ResponseFactory};
use symfony_http_client::response::json_mock_response::JsonMockResponse;
use symfony_http_client::response::mock_response::MockResponse;
use symfony_security_core::Error;
use symfony_security_core::user::OidcUser;
use symfony_security_http::access_token::AccessTokenHandlerInterface;
use symfony_security_http::access_token::oidc::OidcTokenHandler;
use symfony_security_http::access_token::oidc::jose::{
    AlgorithmManager, Es256, Jwk, JwkSet, JwsBuilder,
};
use symfony_security_http::access_token::oidc::oidc_token_handler::ExpiringItem;
use symfony_security_http::authenticator::passport::badge::UserBadge;

const AUDIENCE: &str = "Symfony OIDC";

/// `$this->createMock(LoggerInterface::class)`: counts `error()` calls.
#[derive(Default)]
struct ErrorCountingLogger {
    errors: Mutex<usize>,
}

impl ErrorCountingLogger {
    fn errors(&self) -> usize {
        *self.errors.lock().unwrap()
    }
}

impl LoggerInterface for ErrorCountingLogger {
    fn log(&self, level: LogLevel, _: &str, _: Context) {
        if level == LogLevel::Error {
            *self.errors.lock().unwrap() += 1;
        }
    }
}

/// `$this->createMock(ItemInterface::class)`: records `expiresAfter()`.
#[derive(Default)]
struct MockItem {
    expires_after: Vec<i64>,
}

impl ExpiringItem for MockItem {
    fn expires_after(&mut self, seconds: i64) {
        self.expires_after.push(seconds);
    }
}

fn array(entries: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (name, value) in entries {
        array.insert(*name, value.clone());
    }
    array
}

fn s(value: &str) -> Value {
    Value::from(value)
}

/// `json_encode($claims)`.
fn json(claims: &PhpArray) -> String {
    php_value::json::encode(&Value::Array(claims.clone()), 0, 512)
        .unwrap()
        .json
        .unwrap()
}

fn time() -> i64 {
    php_value::clock::time()
}

fn algorithms() -> AlgorithmManager {
    AlgorithmManager::new(vec![Arc::new(Es256)])
}

/// `getJWK()`.
fn get_jwk() -> Jwk {
    // tip: use https://mkjwk.org/ to generate a JWK
    Jwk::new(array(&[
        ("kty", s("EC")),
        ("crv", s("P-256")),
        ("x", s("0QEAsI1wGI-dmYatdUZoWSRWggLEpyzopuhwk-YUnA4")),
        ("y", s("KYl-qyZ26HobuYwlQh-r0iHX61thfP82qqEku7i0woo")),
        ("d", s("iA_TV2zvftni_9aFAQwFO_9aypfJFCSpcCyevDvz220")),
    ]))
    .unwrap()
}

/// `getSecondJWK()`.
fn get_second_jwk() -> Jwk {
    Jwk::new(array(&[
        ("kty", s("EC")),
        ("d", s("0LCBSOYvrksazPnC0pzwY0P5MWEESUhEzbc2zJEnOsc")),
        ("crv", s("P-256")),
        ("x", s("N1aUu8Pd2WdClkpCQ4QCPnGjYe_bTmDgEaSoxy5LhTw")),
        ("y", s("Yr1v-tCNxE8QgAGlartrJAi343bI8VlAaNvgCOp8Azs")),
    ]))
    .unwrap()
}

/// `getJWKSet()`.
fn get_jwk_set() -> JwkSet {
    JwkSet::new(vec![
        Jwk::new(array(&[
            ("kty", s("EC")),
            ("crv", s("P-256")),
            ("x", s("FtgMtrsKDboRO-Zo0XC7tDJTATHVmwuf9GK409kkars")),
            ("y", s("rWDE0ERU2SfwGYCo1DWWdgFEbZ0MiAXLRBBOzBgs_jY")),
            ("d", s("4G7bRIiKih0qrFxc0dtvkHUll19tTyctoCR3eIbOrO0")),
        ]))
        .unwrap(),
        get_jwk(),
    ])
}

/// `buildJWSWithKey($payload, $jwk)`.
fn build_jws_with_key(payload: &str, jwk: &Jwk) -> String {
    JwsBuilder::new(algorithms())
        .with_payload(payload)
        .sign(jwk, array(&[("alg", s("ES256"))]))
        .unwrap()
        .serialize()
}

/// `buildJWS($payload)`.
fn build_jws(payload: &str) -> String {
    build_jws_with_key(payload, &get_jwk())
}

/// `array_merge($jwk->all(), $extra)`.
fn key_with(jwk: &Jwk, extra: &[(&str, Value)]) -> Value {
    let mut all = jwk.all().clone();
    for (name, value) in extra {
        all.insert(*name, value.clone());
    }
    Value::Array(all)
}

/// `['keys' => $keys]`.
fn keys(keys: Vec<Value>) -> Value {
    let mut list = PhpArray::new();
    for key in keys {
        list.push(key).unwrap();
    }
    Value::Array(array(&[("keys", Value::Array(list))]))
}

/// `new JsonMockResponse($body, $info)`.
fn json_response(body: &Value, info: PhpArray) -> Arc<MockResponse> {
    JsonMockResponse::new(body, info).unwrap()
}

/// `['response_headers' => $headers]`.
fn headers(headers: &[(&str, Value)]) -> PhpArray {
    array(&[("response_headers", Value::Array(array(headers)))])
}

/// `new MockHttpClient($responses)`.
fn client(responses: Vec<Arc<MockResponse>>) -> Arc<MockHttpClient> {
    Arc::new(MockHttpClient::with_factory(ResponseFactory::sequence(
        responses.into_iter().map(FactoryItem::from),
    )))
}

/// `new MockHttpClient($callback)`: the configuration for the discovery
/// URL, the JWKS otherwise.
fn discovery_client(config: Value, jwks: Value, jwks_info: PhpArray) -> Arc<MockHttpClient> {
    Arc::new(MockHttpClient::with_factory(ResponseFactory::callback(
        move |_: &str, url: &[u8], _: &PhpArray| {
            let url = String::from_utf8_lossy(url);
            if url.contains("openid-configuration") {
                return Ok(json_response(&config, PhpArray::new()).into());
            }
            Ok(json_response(&jwks, jwks_info.clone()).into())
        },
    )))
}

fn handler(keyset: Option<JwkSet>, issuers: &[&str]) -> OidcTokenHandler {
    OidcTokenHandler::new(
        algorithms(),
        keyset,
        AUDIENCE,
        issuers.iter().map(|i| (*i).to_owned()).collect(),
        "sub",
        None,
        None,
    )
}

fn clients(clients: &[&Arc<MockHttpClient>]) -> Vec<Arc<dyn HttpClientInterface>> {
    clients
        .iter()
        .map(|c| Arc::clone(*c) as Arc<dyn HttpClientInterface>)
        .collect()
}

fn claims(sub: &str, iss: &str) -> PhpArray {
    let time = time();
    array(&[
        ("iat", Value::Int(time)),
        ("nbf", Value::Int(time)),
        ("exp", Value::Int(time + 3600)),
        ("iss", s(iss)),
        ("aud", s(AUDIENCE)),
        ("sub", s(sub)),
    ])
}

fn assert_bad_credentials<T: std::fmt::Debug>(result: Result<T, Error>) -> Error {
    let e = result.unwrap_err();
    assert!(e.is_a("BadCredentialsException"), "{e:?}");
    e
}

fn identifier(badge: &UserBadge) -> String {
    badge.get_user_identifier().unwrap()
}

#[rstest]
#[case::sub("sub", "e21bf182-1538-406e-8ccb-e25a17aba39f")]
#[case::email("email", "foo@example.com")]
fn testGetsUserIdentifierFromSignedToken(#[case] claim: &str, #[case] expected: &str) {
    let time = time();
    let claims = array(&[
        ("iat", Value::Int(time)),
        ("nbf", Value::Int(time)),
        ("exp", Value::Int(time + 3600)),
        ("iss", s("https://www.example.com")),
        ("aud", s(AUDIENCE)),
        ("sub", s("e21bf182-1538-406e-8ccb-e25a17aba39f")),
        ("email", s("foo@example.com")),
    ]);
    let token = build_jws(&json(&claims));
    let mut expected_arguments = claims.clone();
    expected_arguments.insert(
        "userIdentifier",
        claims.get(&Key::from(claim)).cloned().unwrap(),
    );
    let expected_user = OidcUser::new(&expected_arguments).unwrap();

    let logger_mock = Arc::new(ErrorCountingLogger::default());

    let user_badge = OidcTokenHandler::new(
        algorithms(),
        Some(get_jwk_set()),
        AUDIENCE,
        vec!["https://www.example.com".to_owned()],
        claim,
        Some(Arc::clone(&logger_mock) as Arc<dyn LoggerInterface>),
        None,
    )
    .get_user_badge_from(&token)
    .unwrap();
    let actual_user = (user_badge.get_user_loader().unwrap())(&identifier(&user_badge), None)
        .unwrap()
        .unwrap();

    assert_eq!(0, logger_mock.errors());
    assert_eq!(expected, identifier(&user_badge));
    assert!(
        Value::Array(claims.clone())
            .identical(&Value::Array(user_badge.get_attributes().unwrap().clone()))
    );
    let actual = (&*actual_user as &dyn PhpObject)
        .downcast_ref::<OidcUser>()
        .unwrap();
    assert_eq!(&expected_user, actual);
    assert_eq!(
        php_value::ops::to_string(claims.get(&Key::from(claim)).unwrap())
            .unwrap()
            .to_string_lossy(),
        actual_user.get_user_identifier()
    );
}

/// `getInvalidTokens()`, built when the test runs.
fn invalid_token(name: &str) -> String {
    let time = time();
    let mut claims = array(&[
        ("iat", Value::Int(time)),
        ("nbf", Value::Int(time)),
        ("exp", Value::Int(time + 3600)),
        ("iss", s("https://www.example.com")),
        ("aud", s(AUDIENCE)),
        ("sub", s("e21bf182-1538-406e-8ccb-e25a17aba39f")),
    ]);
    match name {
        "Invalid token" => return "invalid".to_owned(),
        "Token is expired" => {
            claims.insert("iat", Value::Int(time - 3600));
            claims.insert("nbf", Value::Int(time - 3600));
            claims.insert("exp", Value::Int(time - 3590));
            claims.insert("email", s("foo@example.com"));
        }
        "Invalid audience" => {
            claims.insert("exp", Value::Int(time + 3590));
            claims.insert("aud", s("invalid"));
            claims.insert("email", s("foo@example.com"));
        }
        "Missing \"aud\" claim" => {
            claims.remove(&Key::from("aud"));
        }
        "Missing \"iss\" claim" => {
            claims.remove(&Key::from("iss"));
        }
        "Missing \"exp\" claim" => {
            claims.remove(&Key::from("exp"));
        }
        "Missing \"iat\" claim" => {
            claims.remove(&Key::from("iat"));
        }
        _ => unreachable!("{name}"),
    }
    build_jws(&json(&claims))
}

#[rstest]
#[case::invalid_token("Invalid token")]
#[case::token_is_expired("Token is expired")]
#[case::invalid_audience("Invalid audience")]
#[case::missing_aud_claim("Missing \"aud\" claim")]
#[case::missing_iss_claim("Missing \"iss\" claim")]
#[case::missing_exp_claim("Missing \"exp\" claim")]
#[case::missing_iat_claim("Missing \"iat\" claim")]
fn testThrowsAnErrorIfTokenIsInvalid(#[case] name: &str) {
    let token = invalid_token(name);
    let logger_mock = Arc::new(ErrorCountingLogger::default());

    let e = assert_bad_credentials(
        OidcTokenHandler::new(
            algorithms(),
            Some(get_jwk_set()),
            AUDIENCE,
            vec!["https://www.example.com".to_owned()],
            "sub",
            Some(Arc::clone(&logger_mock) as Arc<dyn LoggerInterface>),
            None,
        )
        .get_user_badge_from(&token),
    );
    assert!(e.message.contains("Invalid credentials."));
    assert_eq!(1, logger_mock.errors());
}

#[rstest]
fn testThrowsAnErrorIfUserPropertyIsMissing() {
    let logger_mock = Arc::new(ErrorCountingLogger::default());

    let claims = claims(
        "e21bf182-1538-406e-8ccb-e25a17aba39f",
        "https://www.example.com",
    );
    let token = build_jws(&json(&claims));

    let e = assert_bad_credentials(
        OidcTokenHandler::new(
            algorithms(),
            Some(get_jwk_set()),
            AUDIENCE,
            vec!["https://www.example.com".to_owned()],
            "email",
            Some(Arc::clone(&logger_mock) as Arc<dyn LoggerInterface>),
            None,
        )
        .get_user_badge_from(&token),
    );
    assert!(e.message.contains("Invalid credentials."));
    assert_eq!(1, logger_mock.errors());
}

#[rstest]
fn testChecksTheDatesAgainstTheSystemTimeWithoutAClock() {
    // 2020-01-01 00:00:00 UTC
    let time = 1_577_836_800;
    let _clock = php_value::clock::mock(time);

    let claims = array(&[
        ("iat", Value::Int(time)),
        ("nbf", Value::Int(time)),
        ("exp", Value::Int(time + 3600)),
        ("iss", s("https://www.example.com")),
        ("aud", s(AUDIENCE)),
        ("sub", s("e21bf182-1538-406e-8ccb-e25a17aba39f")),
    ]);
    let handler = handler(Some(get_jwk_set()), &["https://www.example.com"]);

    assert_eq!(
        "e21bf182-1538-406e-8ccb-e25a17aba39f",
        identifier(
            &handler
                .get_user_badge_from(&build_jws(&json(&claims)))
                .unwrap()
        )
    );

    let mut expired = claims;
    expired.insert("exp", Value::Int(time - 1));
    assert_bad_credentials(handler.get_user_badge_from(&build_jws(&json(&expired))));
}

#[rstest]
fn testGetsUserIdentifierWithSingleDiscoveryEndpoint() {
    let mut claims = claims(
        "e21bf182-1538-406e-8ccb-e25a17aba39f",
        "https://www.example.com",
    );
    claims.insert("email", s("foo@example.com"));
    let token = build_jws(&json(&claims));

    let http_client = client(vec![
        json_response(
            &Value::Array(array(&[(
                "jwks_uri",
                s("https://www.example.com/.well-known/jwks.json"),
            )])),
            PhpArray::new(),
        ),
        json_response(
            &keys(vec![key_with(&get_jwk(), &[("use", s("sig"))])]),
            PhpArray::new(),
        ),
    ]);

    let cache = Arc::new(ArrayAdapter::new());
    let mut handler = handler(None, &["https://www.example.com"]);
    handler.enable_discovery(
        Arc::clone(&cache) as _,
        clients(&[&http_client]),
        "oidc_config",
        true,
    );

    let user_badge = handler.get_user_badge_from(&token).unwrap();

    assert_eq!(
        "e21bf182-1538-406e-8ccb-e25a17aba39f",
        identifier(&user_badge)
    );
    assert!(cache.has_item(b"oidc_config").unwrap());
}

#[rstest]
fn testSingleDiscoveryEndpointDoesNotBindKeysToTheAnnouncedIssuer() {
    // multi-tenant metadata announces a templated issuer that no token
    // carries
    let http_client = client(vec![
        json_response(
            &Value::Array(array(&[
                ("issuer", s("https://login.example.com/{tenantid}/v2.0")),
                ("jwks_uri", s("https://login.example.com/common/jwks.json")),
            ])),
            PhpArray::new(),
        ),
        json_response(
            &keys(vec![key_with(&get_jwk(), &[("use", s("sig"))])]),
            PhpArray::new(),
        ),
    ]);

    let mut handler = handler(
        None,
        &[
            "https://login.example.com/tenant1/v2.0",
            "https://login.example.com/tenant2/v2.0",
        ],
    );
    handler.enable_discovery(
        Arc::new(ArrayAdapter::new()),
        clients(&[&http_client]),
        "oidc_config",
        true,
    );

    let user_badge = handler
        .get_user_badge_from(&build_jws_with_key(
            &json(&claims(
                "user-from-tenant2",
                "https://login.example.com/tenant2/v2.0",
            )),
            &get_jwk(),
        ))
        .unwrap();

    assert_eq!("user-from-tenant2", identifier(&user_badge));
}

/// The two providers of the multi-provider tests.
fn two_providers(
    issuer1: &str,
    issuer2: &str,
    headers1: PhpArray,
    headers2: PhpArray,
) -> (Arc<MockHttpClient>, Arc<MockHttpClient>) {
    let provider = |issuer: &str, jwks_uri: &str, jwk: &Jwk, info: PhpArray| {
        client(vec![
            json_response(
                &Value::Array(array(&[("issuer", s(issuer)), ("jwks_uri", s(jwks_uri))])),
                PhpArray::new(),
            ),
            json_response(&keys(vec![key_with(jwk, &[("use", s("sig"))])]), info),
        ])
    };
    (
        provider(
            issuer1,
            "https://provider1.example.com/jwks.json",
            &get_jwk(),
            headers1,
        ),
        provider(
            issuer2,
            "https://provider2.example.com/jwks.json",
            &get_second_jwk(),
            headers2,
        ),
    )
}

const PROVIDERS: [&str; 2] = [
    "https://provider1.example.com",
    "https://provider2.example.com",
];

#[rstest]
fn testGetsUserIdentifierWithMultipleDiscoveryEndpoints() {
    let provider = |issuer: &'static str, jwks_uri: &'static str, jwk: Jwk| {
        discovery_client(
            Value::Array(array(&[("issuer", s(issuer)), ("jwks_uri", s(jwks_uri))])),
            keys(vec![key_with(&jwk, &[("use", s("sig"))])]),
            PhpArray::new(),
        )
    };
    let http_client1 = provider(
        "https://provider1.example.com",
        "https://provider1.example.com/.well-known/jwks.json",
        get_jwk(),
    );
    let http_client2 = provider(
        "https://provider2.example.com",
        "https://provider2.example.com/.well-known/jwks.json",
        get_second_jwk(),
    );

    let cache = Arc::new(ArrayAdapter::new());

    let mut handler = handler(None, &PROVIDERS);
    handler.enable_discovery(
        Arc::clone(&cache) as _,
        clients(&[&http_client1, &http_client2]),
        "oidc_config",
        true,
    );

    let mut claims1 = claims("user-from-provider1", "https://provider1.example.com");
    claims1.insert("email", s("user1@example.com"));
    let token1 = build_jws_with_key(&json(&claims1), &get_jwk());
    let user_badge1 = handler.get_user_badge_from(&token1).unwrap();

    assert_eq!("user-from-provider1", identifier(&user_badge1));

    let mut claims2 = claims("user-from-provider2", "https://provider2.example.com");
    claims2.insert("email", s("user2@example.com"));
    let token2 = build_jws_with_key(&json(&claims2), &get_second_jwk());
    let user_badge2 = handler.get_user_badge_from(&token2).unwrap();

    assert_eq!("user-from-provider2", identifier(&user_badge2));

    assert!(cache.has_item(b"oidc_config.issuer_keysets").unwrap());
}

#[rstest]
fn testDiscoveryKeysAreBoundToIssuers() {
    let (http_client1, http_client2) =
        two_providers(PROVIDERS[0], PROVIDERS[1], PhpArray::new(), PhpArray::new());

    let mut handler = handler(None, &PROVIDERS);
    handler.enable_discovery(
        Arc::new(ArrayAdapter::new()),
        clients(&[&http_client1, &http_client2]),
        "oidc_config",
        true,
    );

    assert_bad_credentials(handler.get_user_badge_from(&build_jws_with_key(
        &json(&claims(
            "user-from-provider2",
            "https://provider2.example.com",
        )),
        &get_jwk(),
    )));
}

#[rstest]
fn testDiscoveryRejectsAnIssuerAnnouncedByTwoProviders() {
    let (http_client1, http_client2) = two_providers(
        "https://provider2.example.com",
        "https://provider2.example.com",
        PhpArray::new(),
        PhpArray::new(),
    );

    let mut handler = handler(None, &PROVIDERS);
    handler.enable_discovery(
        Arc::new(ArrayAdapter::new()),
        clients(&[&http_client1, &http_client2]),
        "oidc_config",
        true,
    );

    let e = assert_bad_credentials(handler.get_user_badge_from(&build_jws_with_key(
        &json(&claims(
            "user-from-provider2",
            "https://provider2.example.com",
        )),
        &get_jwk(),
    )));
    assert_eq!(
        "The OIDC issuer \"https://provider2.example.com\" is announced by more than one discovery document.",
        e.previous.unwrap().message
    );
}

#[rstest]
fn testDiscoveryRejectsAnIssuerThatIsNotAllowed() {
    let (http_client1, http_client2) = two_providers(
        "https://provider1.example.com",
        "https://provider3.example.com",
        PhpArray::new(),
        PhpArray::new(),
    );

    let mut handler = handler(None, &PROVIDERS);
    handler.enable_discovery(
        Arc::new(ArrayAdapter::new()),
        clients(&[&http_client1, &http_client2]),
        "oidc_config",
        true,
    );

    let e = assert_bad_credentials(handler.get_user_badge_from(&build_jws_with_key(
        &json(&claims(
            "user-from-provider1",
            "https://provider1.example.com",
        )),
        &get_jwk(),
    )));
    assert_eq!(
        "The OIDC provider announced the issuer \"https://provider3.example.com\", which is not allowed.",
        e.previous.unwrap().message
    );
}

/// The `testDiscoveryCachesJwksAccording*` tests: two requests, then none.
fn assert_jwks_cached(sub: &str, jwks_headers: PhpArray, cache_key: &str) {
    let token = build_jws(&json(&claims(sub, "https://www.example.com")));

    let request_count = Arc::new(Mutex::new(0));
    let counter = Arc::clone(&request_count);
    let http_client = Arc::new(MockHttpClient::with_factory(ResponseFactory::callback(
        move |_: &str, url: &[u8], _: &PhpArray| {
            *counter.lock().unwrap() += 1;
            if String::from_utf8_lossy(url).contains("openid-configuration") {
                return Ok(json_response(
                    &Value::Array(array(&[(
                        "jwks_uri",
                        s("https://www.example.com/jwks.json"),
                    )])),
                    PhpArray::new(),
                )
                .into());
            }
            Ok(json_response(
                &keys(vec![key_with(&get_jwk(), &[("use", s("sig"))])]),
                jwks_headers.clone(),
            )
            .into())
        },
    )));

    let mut handler = handler(None, &["https://www.example.com"]);
    handler.enable_discovery(
        Arc::new(ArrayAdapter::new()),
        clients(&[&http_client]),
        cache_key,
        true,
    );
    assert_eq!(
        sub,
        identifier(&handler.get_user_badge_from(&token).unwrap())
    );
    assert_eq!(2, *request_count.lock().unwrap());
    assert_eq!(
        sub,
        identifier(&handler.get_user_badge_from(&token).unwrap())
    );
    assert_eq!(2, *request_count.lock().unwrap());
}

#[rstest]
fn testDiscoveryCachesJwksAccordingToCacheControl() {
    assert_jwks_cached(
        "user-cache-control",
        headers(&[("Cache-Control", s("public, max-age=120"))]),
        "oidc_ttl_cc",
    );
}

/// `gmdate('D, d M Y H:i:s \G\M\T', $timestamp)`.
fn http_date(timestamp: i64) -> String {
    php_value::datetime::DateTimeImmutable::from_timestamp(
        timestamp,
        0,
        php_value::datetime::TimeZone::Utc,
    )
    .format("D, d M Y H:i:s \\G\\M\\T")
}

#[rstest]
fn testDiscoveryCachesJwksAccordingToExpires() {
    assert_jwks_cached(
        "user-expires",
        headers(&[("Expires", s(&http_date(time() + 60)))]),
        "oidc_ttl_expires",
    );
}

#[rstest]
#[case::no_cache_headers(&[], 3600)]
#[case::max_age_0(&[("Cache-Control", "max-age=0")], 3600)]
#[case::no_store(&[("Cache-Control", "no-store")], 3600)]
#[case::expires_in_the_past(&[("Expires", "past")], 3600)]
#[case::max_age_beyond_30_days(&[("Cache-Control", "max-age=99999999")], 30 * 24 * 60 * 60)]
fn testDiscoveryBoundsTheLifetimeOfTheCachedJwks(
    #[case] jwks_headers: &[(&str, &str)],
    #[case] expected_ttl: i64,
) {
    let jwks_headers: Vec<(&str, Value)> = jwks_headers
        .iter()
        .map(|(name, value)| {
            let value = if *value == "past" {
                http_date(time() - 60)
            } else {
                (*value).to_owned()
            };
            (*name, s(&value))
        })
        .collect();
    let http_client = client(vec![
        json_response(
            &Value::Array(array(&[(
                "jwks_uri",
                s("https://www.example.com/jwks.json"),
            )])),
            PhpArray::new(),
        ),
        json_response(
            &keys(vec![key_with(&get_jwk(), &[("use", s("sig"))])]),
            headers(&jwks_headers),
        ),
    ]);

    let mut handler = handler(None, &["https://www.example.com"]);
    handler.enable_discovery(
        Arc::new(ArrayAdapter::new()),
        clients(&[&http_client]),
        "oidc_config",
        true,
    );

    let mut item = MockItem::default();

    assert_eq!(
        1,
        count(&handler.compute_discovery_keys(&mut item).unwrap())
    );
    assert_eq!(vec![expected_ttl], item.expires_after);
}

/// `count($value)`.
fn count(value: &Value) -> usize {
    match value {
        Value::Array(array) => array.len(),
        _ => panic!("not an array: {value:?}"),
    }
}

#[rstest]
#[case::max_age_0_and_max_age_120("max-age=0", Some("max-age=120"), 120)]
#[case::no_cache_headers_and_max_age_7200("", Some("max-age=7200"), 3600)]
fn testDiscoveryCachesTheJwksOfSeveralProvidersForTheLowestLifetime(
    #[case] cache_control1: &str,
    #[case] cache_control2: Option<&str>,
    #[case] expected_ttl: i64,
) {
    let headers_of = |cache_control: Option<&str>| match cache_control {
        Some(value) if !value.is_empty() => headers(&[("Cache-Control", s(value))]),
        _ => headers(&[]),
    };
    let (http_client1, http_client2) = two_providers(
        PROVIDERS[0],
        PROVIDERS[1],
        headers_of(Some(cache_control1)),
        headers_of(cache_control2),
    );

    let mut handler = handler(None, &PROVIDERS);
    handler.enable_discovery(
        Arc::new(ArrayAdapter::new()),
        clients(&[&http_client1, &http_client2]),
        "oidc_config",
        true,
    );

    let mut item = MockItem::default();

    assert_eq!(
        2,
        count(&handler.compute_discovery_keys(&mut item).unwrap())
    );
    assert_eq!(vec![expected_ttl], item.expires_after);
}

#[rstest]
fn testComputeDiscoveryKeysReturnsEmptyWhenNoClients() {
    let cache = Arc::new(ArrayAdapter::new());
    let mut handler = handler(None, &["https://www.example.com"]);

    handler.enable_discovery(cache, Vec::new(), "oidc_empty_clients", true);

    let mut item = MockItem::default();

    let e = handler.compute_discovery_keys(&mut item).unwrap_err();
    assert!(e.is_a("LogicException"));
    assert!(e.message.contains("No OIDC discovery client configured."));
    assert_eq!(Vec::<i64>::new(), item.expires_after);
}

/// `new MockResponse('', ['http_code' => $code, 'response_headers' =>
/// ['location' => $location]])`.
fn redirect(code: i64, location: &str) -> Arc<MockResponse> {
    let mut info = headers(&[("location", s(location))]);
    info.insert("http_code", Value::Int(code));
    MockResponse::new("", info)
}

#[rstest]
fn testDiscoveryDoesNotFollowRedirects() {
    let http_client = Arc::new(MockHttpClient::with_factory(ResponseFactory::callback(
        |_: &str, _: &[u8], options: &PhpArray| {
            assert_eq!(
                Some(&Value::Int(0)),
                options.get(&Key::from("max_redirects"))
            );

            Ok(redirect(
                301,
                "https://other.example.com/.well-known/openid-configuration",
            )
            .into())
        },
    )));

    let mut handler = handler(None, &["https://www.example.com"]);
    handler.enable_discovery(
        Arc::new(ArrayAdapter::new()),
        clients(&[&http_client]),
        "oidc_redirected_discovery",
        true,
    );

    let mut item = MockItem::default();

    assert_bad_credentials(handler.compute_discovery_keys(&mut item));
    assert_eq!(Vec::<i64>::new(), item.expires_after);

    assert_eq!(1, http_client.get_requests_count());
}

#[rstest]
fn testJwksDoesNotFollowRedirects() {
    // the options are asserted after the call: the handler turns every
    // exception the response factory raises into a
    // BadCredentialsException, a failed assertion included
    let jwks_options = Arc::new(Mutex::new(PhpArray::new()));
    let recorded = Arc::clone(&jwks_options);
    let http_client = Arc::new(MockHttpClient::with_factory(ResponseFactory::callback(
        move |_: &str, url: &[u8], options: &PhpArray| {
            if url.ends_with(b"/.well-known/openid-configuration") {
                return Ok(json_response(
                    &Value::Array(array(&[(
                        "jwks_uri",
                        s("https://www.example.com/jwks.json"),
                    )])),
                    PhpArray::new(),
                )
                .into());
            }

            *recorded.lock().unwrap() = options.clone();

            Ok(redirect(301, "https://other.example.com/jwks.json").into())
        },
    )));

    let mut handler = handler(None, &["https://www.example.com"]);
    handler.enable_discovery(
        Arc::new(ArrayAdapter::new()),
        clients(&[&http_client]),
        "oidc_redirected_jwks",
        true,
    );

    let mut item = MockItem::default();

    assert_bad_credentials(handler.compute_discovery_keys(&mut item));
    assert_eq!(Vec::<i64>::new(), item.expires_after);

    assert_eq!(
        Some(&Value::Int(0)),
        jwks_options
            .lock()
            .unwrap()
            .get(&Key::from("max_redirects"))
    );
    assert_eq!(2, http_client.get_requests_count());
}

#[rstest]
fn testDiscoveryRejectsJwksUriDowngradedToHttp() {
    let http_client = client(vec![
        json_response(
            &Value::Array(array(&[(
                "jwks_uri",
                s("http://169.254.169.254/latest/meta-data/"),
            )])),
            PhpArray::new(),
        ),
        json_response(
            &keys(vec![key_with(&get_jwk(), &[("use", s("sig"))])]),
            PhpArray::new(),
        ),
    ]);

    let mut handler = handler(None, &["https://www.example.com"]);
    handler.enable_discovery(
        Arc::new(ArrayAdapter::new()),
        clients(&[&http_client]),
        "oidc_insecure_jwks_uri",
        true,
    );

    let mut item = MockItem::default();

    assert_bad_credentials(handler.compute_discovery_keys(&mut item));
    assert_eq!(Vec::<i64>::new(), item.expires_after);

    assert_eq!(1, http_client.get_requests_count());
}

#[rstest]
fn testDiscoveryFollowsJwksUriOfAnIssuerServedOverHttp() {
    let http_client = Arc::new(MockHttpClient::new(
        ResponseFactory::sequence(vec![
            FactoryItem::from(json_response(
                &Value::Array(array(&[(
                    "jwks_uri",
                    s("http://www.example.com/jwks.json"),
                )])),
                PhpArray::new(),
            )),
            FactoryItem::from(json_response(
                &keys(vec![key_with(&get_jwk(), &[("use", s("sig"))])]),
                PhpArray::new(),
            )),
        ]),
        Some("http://www.example.com"),
    ));

    let mut handler = handler(None, &["http://www.example.com"]);
    handler.enable_discovery(
        Arc::new(ArrayAdapter::new()),
        clients(&[&http_client]),
        "oidc_http_issuer",
        true,
    );

    let mut item = MockItem::default();

    assert_eq!(
        1,
        count(&handler.compute_discovery_keys(&mut item).unwrap())
    );
}

#[rstest]
fn testDiscoveryThrowsWhenJwksUriIsMissing() {
    let token = build_jws(&json(&claims(
        "user-missing-jwks-uri",
        "https://www.example.com",
    )));

    let http_client = client(vec![json_response(
        &Value::Array(array(&[("issuer", s("https://www.example.com"))])),
        PhpArray::new(),
    )]);

    let mut handler = handler(None, &["https://www.example.com"]);
    handler.enable_discovery(
        Arc::new(ArrayAdapter::new()),
        clients(&[&http_client]),
        "oidc_missing_jwks_uri",
        true,
    );

    assert_bad_credentials(handler.get_user_badge_from(&token));
}

/// The discovery of the key-usage tests: the JWKS holds `jwks`.
fn key_usage_handler(jwks: Vec<Value>, cache_key: &str, enforce: bool) -> OidcTokenHandler {
    let http_client = client(vec![
        json_response(
            &Value::Array(array(&[(
                "jwks_uri",
                s("https://www.example.com/jwks.json"),
            )])),
            PhpArray::new(),
        ),
        json_response(&keys(jwks), PhpArray::new()),
    ]);

    let mut handler = handler(None, &["https://www.example.com"]);
    handler.enable_discovery(
        Arc::new(ArrayAdapter::new()),
        clients(&[&http_client]),
        cache_key,
        enforce,
    );
    handler
}

/// `$keys[0][$name]`.
fn first_key(keys: &Value, name: &str) -> Value {
    let Value::Array(keys) = keys else {
        panic!("not an array: {keys:?}");
    };
    let Some(Value::Array(key)) = keys.get(&Key::Int(0)) else {
        panic!("no key 0");
    };
    key.get(&Key::from(name)).cloned().unwrap_or(Value::Null)
}

fn list(values: &[&str]) -> Value {
    let mut list = PhpArray::new();
    for value in values {
        list.push(s(value)).unwrap();
    }
    Value::Array(list)
}

#[rstest]
fn testDiscoveryExcludesEncryptionKeys() {
    let handler = key_usage_handler(
        vec![
            key_with(&get_jwk(), &[("use", s("enc"))]),
            key_with(&get_second_jwk(), &[("use", s("sig"))]),
        ],
        "oidc_non_sig_keys",
        false,
    );

    let keys = handler
        .compute_discovery_keys(&mut MockItem::default())
        .unwrap();
    assert_eq!(1, count(&keys));
    assert!(first_key(&keys, "use").identical(&s("sig")));
}

#[rstest]
fn testDiscoveryExcludesEncryptionKeyOps() {
    let handler = key_usage_handler(
        vec![
            key_with(&get_jwk(), &[("key_ops", list(&["encrypt", "decrypt"]))]),
            key_with(&get_second_jwk(), &[("key_ops", list(&["sign", "verify"]))]),
        ],
        "oidc_enc_key_ops",
        false,
    );

    let keys = handler
        .compute_discovery_keys(&mut MockItem::default())
        .unwrap();
    assert_eq!(1, count(&keys));
    assert!(first_key(&keys, "key_ops").identical(&list(&["sign", "verify"])));
}

#[rstest]
fn testDiscoveryIncludesKeysWithoutUsageDesignation() {
    let token = build_jws(&json(&claims(
        "user-no-use-field",
        "https://www.example.com",
    )));

    let mut jwk_data = get_jwk().all().clone();
    jwk_data.remove(&Key::from("d"));

    let handler = key_usage_handler(vec![Value::Array(jwk_data)], "oidc_no_use", false);

    let user_badge = handler.get_user_badge_from(&token).unwrap();

    assert_eq!("user-no-use-field", identifier(&user_badge));
}

#[rstest]
fn testDiscoveryEnforcedUsageOnlyAcceptsExplicitSignatureKeys() {
    let handler = key_usage_handler(
        vec![
            key_with(&get_jwk(), &[("use", s("enc"))]),
            key_with(&get_second_jwk(), &[]),
        ],
        "oidc_enforced",
        true,
    );

    assert!(
        handler
            .compute_discovery_keys(&mut MockItem::default())
            .unwrap()
            .identical(&Value::Array(PhpArray::new()))
    );
}

#[rstest]
fn testDiscoveryEnforcedUsageAcceptsKeyOpsSign() {
    let handler = key_usage_handler(
        vec![
            key_with(&get_jwk(), &[("key_ops", list(&["sign"]))]),
            key_with(&get_second_jwk(), &[("key_ops", list(&["encrypt"]))]),
        ],
        "oidc_enforced_ops",
        true,
    );
    let keys = handler
        .compute_discovery_keys(&mut MockItem::default())
        .unwrap();
    assert_eq!(1, count(&keys));
    assert!(first_key(&keys, "key_ops").identical(&list(&["sign"])));
}
