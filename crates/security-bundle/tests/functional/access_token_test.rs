//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\AccessTokenTest.php.
//!
//! Each test's steps are also compared with PHP's
//! (`data/functional/AccessTokenTest.json`; the cookies' values aside),
//! but for the OIDC tests, which check upstream's assertions only: their
//! tokens are made at run time from the time. The JWE and JWS code is
//! checked against web-token in security-http's tests.
//! After each request the scenario reads the `WWW-Authenticate` header.
//! The tests of the scopes, the resource's metadata, `DPoP`, the
//! introspection and `loginUser()` are in `access_token_scope_test.rs`.
//!
//! Upstream: symfony/security-bundle Tests/Functional/AccessTokenTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_http_kernel::program;
use symfony_security_http::access_token::oidc::jose::{
    Algorithm, AlgorithmManager, Es256, Jwk, JwsBuilder, json_encode,
};
use symfony_security_http::access_token::oidc::jwe::{A128Gcm, EcdhEs, JweBuilder};

use super::access_token_bundle;
use super::app::with_test_case;
use super::scenario::{Outcome, Step, assert_recorded, run};

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\AccessTokenTest";

/// The `WWW-Authenticate` header of an invalid token.
pub const INVALID_TOKEN: &str =
    "Bearer realm=\"My API\",error=\"invalid_token\",error_description=\"Invalid credentials.\"";

/// `$client->request('GET', $path, [], [], $server)`, then the
/// `WWW-Authenticate` header.
pub fn get(path: &'static str, server: PhpArray) -> Vec<Step> {
    vec![
        Step::Request("GET", path, PhpArray::new(), server),
        Step::Header("WWW-Authenticate"),
    ]
}

/// `$client->request('POST', '/foo', $parameters, [], $server)`, then the
/// `WWW-Authenticate` header.
fn post(parameters: PhpArray, server: PhpArray) -> Vec<Step> {
    vec![
        Step::Request("POST", "/foo", parameters, server),
        Step::Header("WWW-Authenticate"),
    ]
}

/// `['CONTENT_TYPE' => 'application/x-www-form-urlencoded']`.
fn form() -> PhpArray {
    php_array!["CONTENT_TYPE" => "application/x-www-form-urlencoded"]
}

/// One server variable.
pub fn server(name: &str, value: &str) -> PhpArray {
    php_array![name => value]
}

/// `json_decode($content, true)`.
pub fn decoded(outcome: &Outcome) -> Value {
    php2rs_compatibility_tools::value::json::decode_assoc(outcome.content().as_bytes(), 512, false)
        .expect("JSON content")
}

/// `['message' => $message]`.
pub fn message(message: &str) -> Value {
    Value::Array(php_array!["message" => message])
}

/// Runs the scenario `name` on the root config `root_config`: the
/// response and its `WWW-Authenticate` header (of the last request).
fn scenario(name: &str, root_config: &str, steps: Vec<Step>) -> Option<(Outcome, Outcome)> {
    program::declare(access_token_bundle::program());
    let outcomes = with_test_case(CLASS, name, |case| {
        let outcomes = run(case, "AccessToken", root_config, steps);
        assert_recorded(CLASS, name, &outcomes);
        outcomes
    })?;
    match outcomes.as_slice() {
        [.., response, header] => Some((response.clone(), header.clone())),
        [] => None,
        other => panic!("no response: {other:?}"),
    }
}

/// The kernel of `root_config` does not boot: the error.
fn boot_error(name: &str, root_config: &str) -> Vec<(String, String)> {
    program::declare(access_token_bundle::program());
    let outcomes = with_test_case(CLASS, name, |case| {
        let outcomes = run(case, "AccessToken", root_config, Vec::new());
        assert_recorded(CLASS, name, &outcomes);
        outcomes
    })
    .unwrap_or_default();
    match outcomes.as_slice() {
        [Outcome::Thrown(chain)] => chain.clone(),
        [] => Vec::new(),
        other => panic!("the kernel booted: {other:?}"),
    }
}

/// `assertSame(200, ...)` and the JSON message.
fn assert_success(outcome: Option<(Outcome, Outcome)>, expected: &str) {
    let Some((response, _)) = outcome else {
        return;
    };
    assert_eq!(200, response.status());
    assert_eq!(message(expected), decoded(&response));
}

/// 401 with the message and the invalid token's `WWW-Authenticate`.
fn assert_invalid_token(outcome: Option<(Outcome, Outcome)>) {
    let Some((response, header)) = outcome else {
        return;
    };
    assert_eq!(401, response.status());
    assert_eq!("Invalid credentials.", response.content());
    assert_eq!(Outcome::Text(INVALID_TOKEN.to_owned()), header);
}

/// The custom failure handler's 500 without `WWW-Authenticate`.
fn assert_custom_failure(outcome: Option<(Outcome, Outcome)>, status: i64) {
    let Some((response, header)) = outcome else {
        return;
    };
    assert_eq!(status, response.status());
    assert_eq!(message("Something went wrong"), decoded(&response));
    assert_eq!(Outcome::None, header);
}

/// A 401 status.
fn assert_unauthorized(outcome: Option<(Outcome, Outcome)>) {
    let Some((response, _)) = outcome else {
        return;
    };
    assert_eq!(401, response.status());
}

/// The kernel's error: one `InvalidConfigurationException`.
fn assert_invalid_configuration(chain: &[(String, String)], expected: &str) {
    let Some((class, message)) = chain.first() else {
        return;
    };
    assert_eq!(
        "Symfony\\Component\\Config\\Definition\\Exception\\InvalidConfigurationException",
        class
    );
    assert_eq!(expected, message);
}

#[test]
fn testNoTokenHandlerConfiguredShouldFail() {
    let chain = boot_error(
        "testNoTokenHandlerConfiguredShouldFail",
        "config_no_handler.yml",
    );
    assert_invalid_configuration(
        &chain,
        "The child config \"token_handler\" under \"security.firewalls.main.access_token\" must be configured.",
    );
}

#[test]
fn testNoTokenExtractorsConfiguredShouldFail() {
    let chain = boot_error(
        "testNoTokenExtractorsConfiguredShouldFail",
        "config_no_extractors.yml",
    );
    assert_invalid_configuration(
        &chain,
        "The path \"security.firewalls.main.access_token.token_extractors\" should have at least 1 element(s) defined.",
    );
}

#[test]
fn testAnonymousAccessIsGranted() {
    let outcome = scenario(
        "testAnonymousAccessIsGranted",
        "config_anonymous.yml",
        get("/bar", PhpArray::new()),
    );
    assert_success(outcome, "Welcome anonymous!");
}

#[test]
fn testDefaultFormEncodedBodySuccess() {
    let outcome = scenario(
        "testDefaultFormEncodedBodySuccess",
        "config_body_default.yml",
        post(php_array!["access_token" => "VALID_ACCESS_TOKEN"], form()),
    );
    assert_success(outcome, "Welcome @dunglas!");
}

#[rstest]
#[case::invalid("testDefaultFormEncodedBodyFailure #0", "INVALID_ACCESS_TOKEN")]
fn testDefaultFormEncodedBodyFailure(#[case] name: &str, #[case] token: &str) {
    let outcome = scenario(
        name,
        "config_body_default.yml",
        post(php_array!["access_token" => token], form()),
    );
    assert_invalid_token(outcome);
}

#[test]
fn testDefaultMissingFormEncodedBodyFail() {
    let outcome = scenario(
        "testDefaultMissingFormEncodedBodyFail",
        "config_body_default.yml",
        get("/foo", PhpArray::new()),
    );
    assert_unauthorized(outcome);
}

#[test]
fn testCustomFormEncodedBodySuccess() {
    let outcome = scenario(
        "testCustomFormEncodedBodySuccess",
        "config_body_custom.yml",
        post(php_array!["secured_token" => "VALID_ACCESS_TOKEN"], form()),
    );
    assert_success(outcome, "Good game @dunglas!");
}

#[rstest]
#[case::invalid("testCustomFormEncodedBodyFailure #0", "INVALID_ACCESS_TOKEN")]
fn testCustomFormEncodedBodyFailure(#[case] name: &str, #[case] token: &str) {
    let outcome = scenario(
        name,
        "config_body_custom.yml",
        post(php_array!["secured_token" => token], form()),
    );
    assert_custom_failure(outcome, 500);
}

#[test]
fn testCustomMissingFormEncodedBodyShouldFail() {
    let outcome = scenario(
        "testCustomMissingFormEncodedBodyShouldFail",
        "config_body_custom.yml",
        post(PhpArray::new(), PhpArray::new()),
    );
    assert_unauthorized(outcome);
}

#[test]
fn testDefaultHeaderAccessTokenSuccess() {
    let outcome = scenario(
        "testDefaultHeaderAccessTokenSuccess",
        "config_header_default.yml",
        get(
            "/foo",
            server("HTTP_AUTHORIZATION", "Bearer VALID_ACCESS_TOKEN"),
        ),
    );
    assert_success(outcome, "Welcome @dunglas!");
}

#[test]
fn testMultipleAccessTokenExtractorSuccess() {
    let outcome = scenario(
        "testMultipleAccessTokenExtractorSuccess",
        "config_multiple_extractors.yml",
        get(
            "/foo",
            server("HTTP_AUTHORIZATION", "Bearer VALID_ACCESS_TOKEN"),
        ),
    );
    assert_success(outcome, "Welcome @dunglas!");
}

#[rstest]
#[case::invalid(
    "testDefaultHeaderAccessTokenFailure #0",
    "HTTP_AUTHORIZATION",
    "Bearer INVALID_ACCESS_TOKEN"
)]
fn testDefaultHeaderAccessTokenFailure(
    #[case] name: &str,
    #[case] header: &str,
    #[case] value: &str,
) {
    let outcome = scenario(
        name,
        "config_header_default.yml",
        get("/foo", server(header, value)),
    );
    assert_invalid_token(outcome);
}

#[rstest]
#[case::token_type(
    "testDefaultMissingHeaderAccessTokenFail #0",
    "HTTP_AUTHORIZATION",
    "JWT INVALID_TOKEN_TYPE"
)]
#[case::missing_header(
    "testDefaultMissingHeaderAccessTokenFail #1",
    "HTTP_X_FOO",
    "Missing-Header"
)]
#[case::other_header(
    "testDefaultMissingHeaderAccessTokenFail #2",
    "HTTP_X_AUTH_TOKEN",
    "this is not a token"
)]
fn testDefaultMissingHeaderAccessTokenFail(
    #[case] name: &str,
    #[case] header: &str,
    #[case] value: &str,
) {
    let outcome = scenario(
        name,
        "config_header_default.yml",
        get("/foo", server(header, value)),
    );
    assert_unauthorized(outcome);
}

#[test]
fn testCustomHeaderAccessTokenSuccess() {
    let outcome = scenario(
        "testCustomHeaderAccessTokenSuccess",
        "config_header_custom.yml",
        get("/foo", server("HTTP_X_AUTH_TOKEN", "VALID_ACCESS_TOKEN")),
    );
    assert_success(outcome, "Good game @dunglas!");
}

#[rstest]
#[case::invalid("testCustomHeaderAccessTokenFailure #0", "INVALID_ACCESS_TOKEN", 500)]
fn testCustomHeaderAccessTokenFailure(
    #[case] name: &str,
    #[case] token: &str,
    #[case] error_code: i64,
) {
    let outcome = scenario(
        name,
        "config_header_custom.yml",
        get("/foo", server("HTTP_X_AUTH_TOKEN", token)),
    );
    let Some((response, header)) = outcome else {
        return;
    };
    assert_eq!(error_code, response.status());
    assert_eq!(Outcome::None, header);
}

#[rstest]
#[case::no_header("testCustomMissingHeaderAccessTokenShouldFail #0", PhpArray::new())]
#[case::authorization(
    "testCustomMissingHeaderAccessTokenShouldFail #1",
    server("HTTP_AUTHORIZATION", "Bearer this is not a token")
)]
fn testCustomMissingHeaderAccessTokenShouldFail(#[case] name: &str, #[case] headers: PhpArray) {
    let outcome = scenario(name, "config_header_custom.yml", get("/foo", headers));
    assert_unauthorized(outcome);
}

#[test]
fn testDefaultQueryAccessTokenSuccess() {
    let outcome = scenario(
        "testDefaultQueryAccessTokenSuccess",
        "config_query_default.yml",
        get("/foo?access_token=VALID_ACCESS_TOKEN", PhpArray::new()),
    );
    assert_success(outcome, "Welcome @dunglas!");
}

#[rstest]
#[case::invalid(
    "testDefaultQueryAccessTokenFailure #0",
    "/foo?access_token=INVALID_ACCESS_TOKEN"
)]
fn testDefaultQueryAccessTokenFailure(#[case] name: &str, #[case] query: &'static str) {
    let outcome = scenario(
        name,
        "config_query_default.yml",
        get(query, PhpArray::new()),
    );
    assert_invalid_token(outcome);
}

#[test]
fn testDefaultMissingQueryAccessTokenFail() {
    let outcome = scenario(
        "testDefaultMissingQueryAccessTokenFail",
        "config_query_default.yml",
        get("/foo", PhpArray::new()),
    );
    assert_unauthorized(outcome);
}

#[test]
fn testCustomQueryAccessTokenSuccess() {
    let outcome = scenario(
        "testCustomQueryAccessTokenSuccess",
        "config_query_custom.yml",
        get("/foo?protection_token=VALID_ACCESS_TOKEN", PhpArray::new()),
    );
    assert_success(outcome, "Good game @dunglas!");
}

#[rstest]
#[case::invalid(
    "testCustomQueryAccessTokenFailure #0",
    "/foo?protection_token=INVALID_ACCESS_TOKEN"
)]
fn testCustomQueryAccessTokenFailure(#[case] name: &str, #[case] query: &'static str) {
    let outcome = scenario(name, "config_query_custom.yml", get(query, PhpArray::new()));
    assert_custom_failure(outcome, 500);
}

#[test]
fn testCustomMissingQueryAccessTokenShouldFail() {
    let outcome = scenario(
        "testCustomMissingQueryAccessTokenShouldFail",
        "config_query_custom.yml",
        get("/foo", PhpArray::new()),
    );
    assert_unauthorized(outcome);
}

/// `catchExceptions(false)`, then the self-contained token.
fn self_contained(name: &str, root_config: &str) -> Option<(Outcome, Outcome)> {
    let mut steps = vec![Step::CatchExceptions(false)];
    steps.extend(get(
        "/foo",
        server("HTTP_AUTHORIZATION", "Bearer SELF_CONTAINED_ACCESS_TOKEN"),
    ));
    scenario(name, root_config, steps)
}

#[test]
fn testSelfContainedTokens() {
    let outcome = self_contained("testSelfContainedTokens", "config_self_contained_token.yml");
    assert_success(outcome, "Welcome @dunglas!");
}

#[test]
fn testCustomUserLoader() {
    let outcome = self_contained("testCustomUserLoader", "config_custom_user_loader.yml");
    assert_success(outcome, "Welcome @dunglas!");
}

#[test]
fn testCasSuccess() {
    let mut steps = vec![Step::CasMock];
    steps.extend(get("/foo?ticket=PGTIOU-84678-8a9d", PhpArray::new()));
    let outcome = scenario("testCasSuccess", "config_cas.yml", steps);
    assert_success(outcome, "Welcome @dunglas!");
}

/// Runs `steps` on `root_config` without comparing them with PHP (the
/// OIDC tests): the response and its `WWW-Authenticate` header.
fn oidc_scenario(name: &str, root_config: &str, token: &str) -> Option<(Outcome, Outcome)> {
    program::declare(access_token_bundle::program());
    let steps = get(
        "/foo",
        server("HTTP_AUTHORIZATION", &format!("Bearer {token}")),
    );
    let outcomes = with_test_case(CLASS, name, |case| {
        run(case, "AccessToken", root_config, steps)
    })?;
    match outcomes.as_slice() {
        [.., response, header] => Some((response.clone(), header.clone())),
        [] => None,
        other => panic!("no response: {other:?}"),
    }
}

/// `time()`.
fn time() -> i64 {
    php2rs_compatibility_tools::value::clock::time()
}

/// The claims of `validAccessTokens()`.
fn claims(time: i64) -> PhpArray {
    php_array![
        "iat" => time,
        "nbf" => time,
        "exp" => time + 3600,
        "iss" => "https://www.example.com",
        "aud" => "Symfony OIDC",
        "sub" => "e21bf182-1538-406e-8ccb-e25a17aba39f",
        "username" => "dunglas",
    ]
}

/// `$claims` with `$key` set to `$value` (`[...$claims, $key => $value]`).
fn with(mut array: PhpArray, key: &str, value: impl Into<Value>) -> PhpArray {
    array.insert(key, value.into());
    array
}

/// `createJws($claims)`: with the header `['typ' => 'at+jwt']`.
fn create_jws(claims: PhpArray) -> String {
    create_jws_with(claims, php_array!["typ" => "at+jwt"])
}

/// `createJws($claims, $header)`.
fn create_jws_with(claims: PhpArray, header: PhpArray) -> String {
    let key = Jwk::new(php_array![
        "kty" => "EC",
        "crv" => "P-256",
        "x" => "0QEAsI1wGI-dmYatdUZoWSRWggLEpyzopuhwk-YUnA4",
        "y" => "KYl-qyZ26HobuYwlQh-r0iHX61thfP82qqEku7i0woo",
        "d" => "iA_TV2zvftni_9aFAQwFO_9aypfJFCSpcCyevDvz220",
    ])
    .unwrap();
    JwsBuilder::new(AlgorithmManager::new(vec![Arc::new(Es256)]))
        .with_payload(json_encode(&Value::Array(claims)).unwrap())
        .sign(&key, with(header, "alg", "ES256"))
        .unwrap()
        .serialize()
}

/// `createJwe($input, $header)`.
fn create_jwe(input: &str, header: &PhpArray) -> String {
    let jwk = Jwk::new(php_array![
        "kty" => "EC",
        "use" => "enc",
        "crv" => "P-256",
        "kid" => "enc-1720876375",
        "x" => "4P27-OB2s5ZP3Zt5ExxQ9uFrgnGaMK6wT1oqd5bJozQ",
        "y" => "CNh-ZbKJBvz6hJ8JOulXclACP2OuoO2PtqT6WC8tLcU",
    ])
    .unwrap();
    let mut shared = php_array!["alg" => "ECDH-ES", "enc" => "A128GCM"];
    for (key, value) in header.iter() {
        shared.insert(key.clone(), value.clone());
    }
    JweBuilder::new(AlgorithmManager::from_algorithms(vec![
        Algorithm::KeyEncryption(Arc::new(EcdhEs)),
        Algorithm::ContentEncryption(Arc::new(A128Gcm)),
    ]))
    .with_payload(input)
    .with_shared_protected_header(shared)
    .build(&jwk)
    .unwrap()
    .serialize()
}

/// `validAccessTokens()`.
fn valid_access_token(case: &str) -> String {
    let claims = claims(time());
    match case {
        "jws" => create_jws(claims),
        _ => create_jwe(&create_jws(claims), &PhpArray::new()),
    }
}

#[rstest]
#[case::jws("#0", "jws")]
#[case::jwe("#1", "jwe")]
fn testOidcSuccess(#[case] name: &str, #[case] token: &str) {
    let outcome = oidc_scenario(
        &format!("testOidcSuccess {name}"),
        "config_oidc.yml",
        &valid_access_token(token),
    );
    assert_success(outcome, "Welcome @dunglas!");
}

/// `invalidAccessTokens()`.
fn invalid_access_token(case: &str) -> String {
    let time = time();
    let claims = claims(time);
    match case {
        "aud" => create_jws(with(claims, "aud", "Invalid Audience")),
        "iss" => create_jws(with(claims, "iss", "Invalid Issuer")),
        "exp" => create_jws(with(claims, "exp", time - 3600)),
        "nbf" => create_jws(with(claims, "nbf", time + 3600)),
        "iat" => create_jws(with(claims, "iat", time + 3600)),
        "username" => create_jws(with(claims, "username", "Invalid Username")),
        "jwe_exp" => create_jwe(&create_jws(claims), &php_array!["exp" => time - 3600]),
        "jwe_cty" => create_jwe(&create_jws(claims), &php_array!["cty" => "x-specific"]),
        "typ" => create_jws_with(claims, php_array!["typ" => "JWT"]),
        _ => create_jws_with(claims, PhpArray::new()),
    }
}

#[rstest]
#[case::aud("#0", "aud")]
#[case::iss("#1", "iss")]
#[case::exp("#2", "exp")]
#[case::nbf("#3", "nbf")]
#[case::iat("#4", "iat")]
#[case::username("#5", "username")]
#[case::jwe_exp("#6", "jwe_exp")]
#[case::jwe_cty("#7", "jwe_cty")]
#[case::typ("#8", "typ")]
#[case::no_typ("#9", "no_typ")]
fn testOidcFailure(#[case] name: &str, #[case] token: &str) {
    let outcome = oidc_scenario(
        &format!("testOidcFailure {name}"),
        "config_oidc.yml",
        &invalid_access_token(token),
    );
    assert_oidc_failure(outcome);
}

/// `assertSame(401, ...)` and the invalid token's `WWW-Authenticate`.
fn assert_oidc_failure(outcome: Option<(Outcome, Outcome)>) {
    let Some((response, header)) = outcome else {
        return;
    };
    assert_eq!(401, response.status());
    assert_eq!(Outcome::Text(INVALID_TOKEN.to_owned()), header);
}

/// The JWS of the tests of enforced encryption.
fn past_jws() -> String {
    let time = time();
    create_jws(php_array![
        "iat" => time - 1,
        "nbf" => time - 1,
        "exp" => time + 3600,
        "iss" => "https://www.example.com",
        "aud" => "Symfony OIDC",
        "sub" => "e21bf182-1538-406e-8ccb-e25a17aba39f",
        "username" => "dunglas",
    ])
}

#[test]
fn testOidcFailureWithJweEnforced() {
    let token = past_jws();
    let outcome = oidc_scenario(
        "testOidcFailureWithJweEnforced",
        "config_oidc_jwe.yml",
        &token,
    );
    assert_oidc_failure(outcome);
}

#[test]
fn testOidcDiscoveryFailureWithJweEnforced() {
    let outcome = oidc_scenario(
        "testOidcDiscoveryFailureWithJweEnforced",
        "config_oidc_jwe_discovery.yml",
        &past_jws(),
    );
    assert_oidc_failure(outcome);
}

#[test]
fn testOidcDiscoverySuccessWithJwe() {
    let outcome = oidc_scenario(
        "testOidcDiscoverySuccessWithJwe",
        "config_oidc_jwe_discovery.yml",
        &create_jwe(&past_jws(), &PhpArray::new()),
    );
    assert_success(outcome, "Welcome @dunglas!");
}
