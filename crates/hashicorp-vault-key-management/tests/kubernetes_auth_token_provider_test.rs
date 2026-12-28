//! Port of Symfony\Component\KeyManagement\Bridge\HashiCorpVault\Tests\KubernetesAuthTokenProviderTest.php.
//!
//! Upstream: symfony/hashicorp-vault-key-management Tests/KubernetesAuthTokenProviderTest.php

use std::path::PathBuf;
use std::sync::Arc;

use php2rs_compatibility_tools::value::url::bin2hex;
use php2rs_compatibility_tools::value::{PhpArray, Value, clock};
use php2rs_rustfony_hashicorp_vault_key_management::{
    KubernetesAuthTokenProvider, TokenProviderInterface as _,
};
use rstest::rstest;
use symfony_http_client::{Exception, MockBody, MockHttpClient, MockResponse};
use symfony_key_management::crypto::random_bytes;
use symfony_key_management::exception::RUNTIME;

use crate::support::{
    assert_throws, assert_throws_message, decoded, mock, never, ok, redirection, response, single,
};

const VAULT: &str = "https://vault.local/v1/";

/// The file of the service account's token (`setUp()`, `tearDown()`).
pub struct JwtFile(PathBuf);

impl JwtFile {
    pub fn new(content: &str) -> Self {
        let id = String::from_utf8(bin2hex(&random_bytes(8).unwrap())).unwrap();
        let path = std::env::temp_dir().join(format!("sf_vault_jwt_{id}"));
        std::fs::write(&path, content).unwrap();
        Self(path)
    }

    pub fn write(&self, content: &str) {
        std::fs::write(&self.0, content).unwrap();
    }

    pub fn path(&self) -> Vec<u8> {
        php2rs_compatibility_tools::value::path::from_path(&self.0)
    }
}

impl Drop for JwtFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn jwt() -> JwtFile {
    JwtFile::new("service-account.jwt\n")
}

fn provider(client: Arc<MockHttpClient>, jwt: &JwtFile) -> KubernetesAuthTokenProvider {
    KubernetesAuthTokenProvider::new(client, "app-role").with_jwt_path(jwt.path())
}

fn login(token: &str, lease_duration: i64) -> Arc<MockResponse> {
    ok(format!(
        r#"{{"auth":{{"client_token":"{token}","lease_duration":{lease_duration}}}}}"#
    ))
}

fn token(provider: &KubernetesAuthTokenProvider) -> String {
    let token = provider.get_token().unwrap();
    token.to_string_lossy().into_owned()
}

#[test]
fn testLogsInWithTheRoleAndTheServiceAccountToken() {
    let (client, requests) = mock(VAULT, |_, _| login("hvs.token", 3600));
    assert_eq!("hvs.token", token(&provider(client, &jwt())));
    let request = requests.one();
    assert_eq!("POST", request.method);
    assert_eq!("https://vault.local/v1/auth/kubernetes/login", request.url);
    assert_eq!(
        decoded(r#"{"role":"app-role","jwt":"service-account.jwt"}"#),
        request.json()
    );
}

#[test]
fn testTokenIsCachedAcrossCalls() {
    let (client, requests) = mock(VAULT, |_, _| login("cached", 3600));
    let jwt = jwt();
    let provider = provider(client, &jwt);
    token(&provider);
    token(&provider);
    assert_eq!(1, requests.count());
}

#[test]
fn testOnlyTheMatchingTokenIsInvalidatedAndTheRotatedServiceAccountTokenIsReadAtTheNextLogin() {
    let (client, requests) = mock(VAULT, |_, count| login(&format!("T{count}"), 3600));
    let jwt = jwt();
    let provider = provider(client, &jwt);
    assert_eq!("T1", token(&provider));

    jwt.write("rotated.jwt");
    provider.invalidate_token(b"older");
    assert_eq!("T1", token(&provider));
    provider.invalidate_token(b"T1");
    assert_eq!("T2", token(&provider));

    let sent: Vec<_> = requests
        .all()
        .iter()
        .map(|request| request.field("jwt").unwrap())
        .collect();
    assert_eq!(vec!["service-account.jwt", "rotated.jwt"], sent);
}

#[rstest]
#[case::refreshed_a_margin_before_a_long_lease_ends(3600, 3539, 3541)]
#[case::refreshed_halfway_through_a_short_lease(20, 9, 11)]
fn testTokenIsRefreshedBeforeItsLeaseEnds(
    #[case] lease_duration: i64,
    #[case] still_cached_after: i64,
    #[case] refreshed_after: i64,
) {
    let _clock = clock::mock(clock::time());
    let (client, requests) = mock(VAULT, move |_, _| login("T", lease_duration));
    let jwt = jwt();
    let provider = provider(client, &jwt);
    token(&provider);
    clock::sleep(still_cached_after);
    token(&provider);
    assert_eq!(1, requests.count());

    clock::sleep(refreshed_after - still_cached_after);
    token(&provider);
    assert_eq!(2, requests.count());
}

#[test]
fn testTokenWithoutLeaseIsCachedUntilInvalidated() {
    let _clock = clock::mock(clock::time());
    let (client, requests) = mock(VAULT, |_, _| login("T", 0));
    let jwt = jwt();
    let provider = provider(client, &jwt);
    token(&provider);
    clock::sleep(10 * 365 * 86400);
    token(&provider);
    assert_eq!(1, requests.count());
}

#[test]
fn testRejectedLoginReportsTheVaultErrors() {
    let body = r#"{"errors":["invalid role name \"app-role\"",["nested"]]}"#;
    let client = single(VAULT, response(400, body));
    assert_throws_message(
        RUNTIME,
        "Vault Kubernetes login failed (HTTP 400): \"invalid role name \"app-role\"\".",
        provider(client, &jwt()).get_token(),
    );
}

fn refused() -> Arc<MockResponse> {
    let mut info = PhpArray::new();
    info.insert("error", Value::from("Connection refused."));
    MockResponse::new("", info)
}

fn reset_connection() -> Arc<MockResponse> {
    let pieces = [
        Ok(b"{\"au".to_vec()),
        Err(Exception::transport("Connection reset.")),
    ];
    ok(MockBody::iter(pieces.into_iter()))
}

#[rstest]
#[case::transport_failure(refused(), "Failed to reach Vault.")]
#[case::transport_failure_while_reading_the_body(
    reset_connection(),
    "Failed to read the Vault login response (HTTP 200)"
)]
#[case::non_json_body(ok("<html>"), "non-JSON")]
#[case::missing_auth(ok(r#"{"data":[]}"#), "malformed")]
#[case::empty_client_token(login("", 60), "malformed")]
#[case::non_integer_lease(
    ok(r#"{"auth":{"client_token":"T","lease_duration":"60"}}"#),
    "malformed"
)]
#[case::negative_lease(login("T", -1), "malformed")]
#[case::redirect(redirection(), "HTTP 307")]
fn testBrokenLoginResponsesSurfaceAsRuntimeException(
    #[case] response: Arc<MockResponse>,
    #[case] message: &str,
) {
    let jwt = jwt();
    let provider = provider(single(VAULT, response), &jwt);
    assert_throws_message(RUNTIME, message, provider.get_token());
}

#[test]
fn testMissingServiceAccountTokenIsReportedWithoutLoggingIn() {
    let missing = [&*jwt().path(), b".missing"].concat();
    let provider =
        KubernetesAuthTokenProvider::new(never(VAULT), "app-role").with_jwt_path(missing.clone());
    let e = assert_throws(RUNTIME, provider.get_token());
    let expected = format!(
        "Cannot read the Kubernetes service-account token from \"{}\".",
        String::from_utf8(missing).unwrap()
    );
    assert_eq!(expected, e.message.to_string_lossy());
}

#[test]
fn testEmptyServiceAccountTokenIsReportedWithoutLoggingIn() {
    let empty = JwtFile::new("\n");
    let provider = provider(never(VAULT), &empty);
    assert_throws_message(RUNTIME, "is empty", provider.get_token());
}

#[test]
fn testCustomMountPointAndNamespace() {
    let (client, requests) = mock(VAULT, |_, _| login("T", 60));
    let jwt = jwt();
    let provider = provider(client, &jwt)
        .with_mount_point("k8s/prod cluster")
        .with_namespace("tenant-acme");
    token(&provider);
    let request = requests.one();
    assert_eq!(
        "https://vault.local/v1/auth/k8s/prod%20cluster/login",
        request.url
    );
    assert_eq!(Some("tenant-acme"), request.header("X-Vault-Namespace"));
}
