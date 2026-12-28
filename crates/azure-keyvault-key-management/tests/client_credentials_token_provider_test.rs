//! Port of Symfony\Component\KeyManagement\Bridge\AzureKeyVault\Tests\ClientCredentialsTokenProviderTest.php.
//!
//! Upstream: symfony/azure-keyvault-key-management Tests/ClientCredentialsTokenProviderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, vars};
use php2rs_rustfony_azure_keyvault_key_management::{
    ClientCredentialsTokenProvider, TokenProviderInterface as _,
};
use symfony_http_client::{HttpClientInterface as _, MockHttpClient, MockResponse};
use symfony_key_management::exception::RUNTIME;

use crate::support::{
    assert_throws, assert_throws_message, cut, mock, ok, redirection, response, single,
};

const VAULT: &str = "https://my-vault.vault.azure.net/";

fn provider(client: Arc<MockHttpClient>) -> ClientCredentialsTokenProvider {
    ClientCredentialsTokenProvider::new(client, "t", "c", "s")
}

fn token(provider: &ClientCredentialsTokenProvider) -> String {
    let token = provider.get_token().unwrap();
    token.to_string_lossy().into_owned()
}

/// A provider whose endpoint gives `response`.
fn answered(response: Arc<MockResponse>) -> ClientCredentialsTokenProvider {
    provider(single(VAULT, response))
}

#[test]
fn testTokenIsFetchedFromTheTenantTokenEndpoint() {
    let (client, requests) = mock(VAULT, |_, _| {
        ok(r#"{"access_token":"eyJ.token","expires_in":3600,"token_type":"Bearer"}"#)
    });
    let provider =
        ClientCredentialsTokenProvider::new(client, "tenant-id", "client-id", "client-secret");
    assert_eq!("eyJ.token", token(&provider));

    let request = requests.one();
    assert_eq!("POST", request.method);
    assert_eq!(
        "https://login.microsoftonline.com/tenant-id/oauth2/v2.0/token",
        request.url
    );
    let form = vars::parse_str(request.body.as_bytes());
    let field = |name: &str| form.get(&Key::from(name)).cloned().unwrap();
    assert_eq!(Value::from("client_credentials"), field("grant_type"));
    assert_eq!(Value::from("client-id"), field("client_id"));
    assert_eq!(Value::from("client-secret"), field("client_secret"));
    assert_eq!(
        Value::from("https://vault.azure.net/.default"),
        field("scope")
    );
}

#[test]
fn testTokenIsCachedAcrossCalls() {
    let (client, requests) = mock(VAULT, |_, _| {
        ok(r#"{"access_token":"cached","expires_in":3600}"#)
    });
    let provider = provider(client);
    token(&provider);
    token(&provider);
    token(&provider);
    assert_eq!(1, requests.count());
}

#[test]
fn testOnlyTheMatchingCachedTokenIsInvalidated() {
    let (client, requests) = mock(VAULT, |_, count| {
        ok(format!(
            r#"{{"access_token":"T{count}","expires_in":3600}}"#
        ))
    });
    let provider = provider(client);
    provider.invalidate_token(b"missing");
    assert_eq!(0, requests.count());
    assert_eq!("T1", token(&provider));

    provider.invalidate_token(b"older");
    assert_eq!("T1", token(&provider));
    assert_eq!(1, requests.count());

    provider.invalidate_token(b"T1");
    assert_eq!(1, requests.count());
    assert_eq!("T2", token(&provider));
    provider.invalidate_token(b"T1");
    assert_eq!("T2", token(&provider));
    assert_eq!(2, requests.count());
}

#[test]
fn testHttpErrorSurfacesAsRuntimeException() {
    let body = r#"{"error":"invalid_client","error_description":"AADSTS7000215"}"#;
    let result = answered(response(401, body)).get_token();
    assert_throws_message(RUNTIME, "HTTP 401", result);
}

#[test]
fn testMalformedResponseSurfacesAsRuntimeException() {
    let result = answered(ok(r#"{"nope":"nope"}"#)).get_token();
    assert_throws(RUNTIME, result);
}

#[test]
fn testNonJsonErrorBodySurfacesAsRuntimeExceptionWithoutTheBody() {
    let answer = response(503, "<html>load balancer error page</html>");
    let e = assert_throws_message(RUNTIME, "HTTP 503", answered(answer).get_token());
    assert!(!e.message.to_string_lossy().contains("<html>"));
}

#[test]
fn testRedirectResponseSurfacesAsRuntimeException() {
    let answer = response(301, "<html>moved</html>");
    let e = assert_throws_message(RUNTIME, "HTTP 301", answered(answer).get_token());
    assert!(!e.message.to_string_lossy().contains("<html>"));
}

#[test]
fn testRedirectsAreNotFollowed() {
    let answer = redirection();
    let mut options = PhpArray::new();
    options.insert("max_redirects", Value::Int(20));
    let client = single(VAULT, Arc::clone(&answer)).with_options(options);
    assert_throws(RUNTIME, provider(Arc::new(client.unwrap())).get_token());
    let options = answer.get_request_options();
    assert_eq!(
        Some(&Value::Int(0)),
        options.get(&Key::from("max_redirects"))
    );
}

#[test]
fn testTransportErrorWhileReadingTheBodySurfacesAsRuntimeException() {
    let result = answered(cut(200, "{\"acc")).get_token();
    assert_throws_message(RUNTIME, "HTTP 200", result);
}

#[test]
fn testArrayValuedErrorDescriptionIsReportedAsUnknown() {
    let result = answered(response(400, r#"{"error_description":["a"]}"#)).get_token();
    assert_throws_message(RUNTIME, "(HTTP 400): \"unknown error\"", result);
}

#[test]
fn testNumericStringExpiresInIsAccepted() {
    let answer = ok(r#"{"access_token":"eyJ.token","expires_in":"3599"}"#);
    assert_eq!("eyJ.token", token(&answered(answer)));
}
