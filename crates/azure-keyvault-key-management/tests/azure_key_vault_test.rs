//! Port of Symfony\Component\KeyManagement\Bridge\AzureKeyVault\Tests\AzureKeyVaultTest.php.
//!
//! Upstream: symfony/azure-keyvault-key-management Tests/AzureKeyVaultTest.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_azure_keyvault_key_management::{
    AzureKeyVault, ClientCredentialsTokenProvider, TokenProviderInterface,
};
use rstest::rstest;
use symfony_http_client::{HttpClientInterface as _, MockHttpClient, MockResponse};
use symfony_key_management::exception::{
    DECRYPTION_FAILED, INVALID_ARGUMENT, KEY_NOT_FOUND, RUNTIME, UNSUPPORTED_OPERATION, is_a,
    runtime,
};
use symfony_key_management::{
    Ciphertext, DataKeyGeneratorInterface as _, DecrypterInterface as _, EncrypterInterface as _,
    base64_url_safe,
};

use crate::support::{
    Request, StaticToken, Tokens, assert_throws, assert_throws_message, counting_cancels, cut,
    decoded, mock, never, ok, plaintext, redirection, response, single, transport_exception,
};

const VAULT: &str = "https://my-vault.vault.azure.net/";
const AAD: &[u8] = b"tenant=acme";

fn kms(client: Arc<MockHttpClient>) -> AzureKeyVault {
    AzureKeyVault::new(client, Arc::new(StaticToken("T")))
}

fn aead(client: Arc<MockHttpClient>) -> AzureKeyVault {
    kms(client).with_algorithms("A256GCM", "A256GCM").unwrap()
}

/// `['kid' => VAULT.'keys/'.$keyId, 'value' => $value]`.
fn written(key_id: &str, value: &str) -> Arc<MockResponse> {
    ok(format!(
        r#"{{"kid":"{VAULT}keys/{key_id}","value":"{value}"}}"#
    ))
}

/// `['value' => Base64UrlSafe::encode($plaintext)]`.
fn opened(plaintext: &[u8]) -> Arc<MockResponse> {
    let value = base64_url_safe::encode(plaintext);
    ok(format!(r#"{{"value":"{value}"}}"#))
}

/// `['error' => ['message' => $message]]`.
fn refused(status: i64, message: &str) -> Arc<MockResponse> {
    response(status, format!(r#"{{"error":{{"message":"{message}"}}}}"#))
}

fn blob(ciphertext: &Ciphertext) -> String {
    ciphertext.blob.to_string_lossy().into_owned()
}

fn key_id(ciphertext: &Ciphertext) -> String {
    ciphertext.key_id.to_string_lossy().into_owned()
}

/// `addressedVersion($url, $latestVersion)`.
fn addressed_version(url: &str, latest: &str) -> String {
    let path = url.strip_prefix("https://").unwrap();
    let path = path.split('?').next().unwrap();
    let segments: Vec<&str> = path.split('/').collect();
    match segments[..] {
        [_, _, _, version, _] => version.to_owned(),
        _ => latest.to_owned(),
    }
}

/// The version that Azure uses for a request without one.
#[derive(Clone)]
struct Latest(Arc<Mutex<&'static str>>);

impl Latest {
    fn new() -> Self {
        Self(Arc::new(Mutex::new("v1")))
    }

    fn rotate(&self) {
        *self.0.lock().unwrap() = "v2";
    }

    fn addressed(&self, request: &Request) -> String {
        addressed_version(&request.url, *self.0.lock().unwrap())
    }
}

#[test]
fn testEncryptWithRsaSendsBase64UrlValueAndReturnsAzureBlob() {
    let (client, requests) = mock(VAULT, |_, _| written("app-key/v1", "CipherFromAzure"));
    let kms = AzureKeyVault::new(client, Arc::new(StaticToken("TOKEN")));
    let ciphertext = kms.encrypt(b"app-key", b"hello", b"").unwrap();
    assert_eq!("app-key/v1", key_id(&ciphertext));
    assert_eq!("RSA-OAEP-256.CipherFromAzure", blob(&ciphertext));

    let request = requests.one();
    assert_eq!("POST", request.method);
    assert_eq!(
        format!("{VAULT}keys/app-key/encrypt?api-version=7.4"),
        request.url
    );
    assert_eq!(Some("RSA-OAEP-256"), request.field("alg").as_deref());
    assert_eq!(
        Some(base64_url_safe::encode(b"hello")),
        request.field("value")
    );
    assert_eq!(Some("Bearer TOKEN"), request.header("Authorization"));
}

#[test]
fn testCiphertextStaysReadableAfterTheKeyIsRotated() {
    let latest = Latest::new();
    let versions = latest.clone();
    let (client, requests) = mock(VAULT, move |request, _| {
        let version = versions.addressed(request);
        let sealed = format!("ciphertext-under-{version}");
        if request.url.contains("/encrypt?") {
            written(&format!("app-key/{version}"), &sealed)
        } else if request.field("value") == Some(sealed) {
            opened(b"hello")
        } else {
            refused(400, "the ciphertext was produced by another key version")
        }
    });
    let kms = kms(client);
    let ciphertext = kms.encrypt(b"app-key", b"hello", b"").unwrap();
    latest.rotate();
    assert_eq!(b"hello", &*kms.decrypt(&ciphertext, b"").unwrap());
    assert_eq!(
        format!("{VAULT}keys/app-key/v1/decrypt?api-version=7.4"),
        requests.urls()[1]
    );
}

#[test]
fn testWrappedDataKeyStaysUnwrappableAfterTheKeyIsRotated() {
    let latest = Latest::new();
    let versions = latest.clone();
    let wrapped = Mutex::new(HashMap::new());
    let (client, requests) = mock(VAULT, move |request, _| {
        let version = versions.addressed(request);
        let value = request.field("value").unwrap();
        let sealed = format!("wrapped-under-{version}");
        if request.url.contains("/wrapkey?") {
            wrapped.lock().unwrap().insert(version.clone(), value);
            written(&format!("app-key/{version}"), &sealed)
        } else if value == sealed {
            let value = wrapped.lock().unwrap()[&version].clone();
            ok(format!(r#"{{"value":"{value}"}}"#))
        } else {
            refused(400, "the wrapped key was produced by another key version")
        }
    });
    let kms = kms(client);
    let data_key = kms.generate_data_key(b"app-key", 32, b"").unwrap();
    latest.rotate();
    let unwrapped = kms.unwrap_data_key(&data_key.wrapped, b"").unwrap();
    assert_eq!(plaintext(&data_key), plaintext(&unwrapped));
    assert_eq!(
        format!("{VAULT}keys/app-key/v1/unwrapkey?api-version=7.4"),
        requests.urls()[1]
    );
}

#[test]
fn testTheRecordedKeyIdKeepsTheRequestedNameAndAddsTheReportedVersion() {
    let kms = kms(single(VAULT, written("App-Key/abc123", "ciphertext")));
    let ciphertext = kms.encrypt(b"app-key", b"hello", b"").unwrap();
    assert_eq!("app-key/abc123", key_id(&ciphertext));
}

#[test]
fn testTheRecordedKeyIdOfAPinnedRequestKeepsItsSpelling() {
    let kid = "https://MY-VAULT.VAULT.AZURE.NET/KEYS/APP-KEY/V1";
    let answer = ok(format!(r#"{{"kid":"{kid}","value":"ciphertext"}}"#));
    let kms = kms(single(VAULT, answer));
    let ciphertext = kms.encrypt(b"app-key/v1", b"hello", b"").unwrap();
    assert_eq!("app-key/v1", key_id(&ciphertext));
}

/// `provideUnusableOperationKeyIds()`, as JSON.
fn unusable_key_ids() -> [(&'static str, String); 6] {
    let kid = |path: &str| format!("\"{VAULT}{path}\"");
    [
        ("missing", "null".to_owned()),
        ("non-string", "123".to_owned()),
        ("versionless", kid("keys/app-key")),
        ("unexpected path", kid("secrets/app-key/v1")),
        ("extra segment", kid("keys/app-key/v1/extra")),
        ("malformed version", kid("keys/app-key/v_1")),
    ]
}

fn answering_kid(kid: &str) -> AzureKeyVault {
    let answer = ok(format!(r#"{{"kid":{kid},"value":"ciphertext"}}"#));
    kms(single(VAULT, answer))
}

const NO_VERSION: &str = "Azure Key Vault did not report the version of the key it used.";
const UNEXPECTED: &str = "Azure Key Vault returned an unexpected key identifier.";

#[test]
fn testEncryptFailsWhenAVersionlessRequestGetsNoUsableKeyId() {
    for (_, kid) in unusable_key_ids() {
        let result = answering_kid(&kid).encrypt(b"app-key", b"hello", b"");
        assert_throws_message(RUNTIME, NO_VERSION, result);
    }
}

#[test]
fn testGenerateDataKeyFailsWhenAVersionlessRequestGetsNoUsableKeyId() {
    for (_, kid) in unusable_key_ids() {
        let result = answering_kid(&kid).generate_data_key(b"app-key", 32, b"");
        assert_throws_message(RUNTIME, NO_VERSION, result);
    }
}

#[test]
fn testEncryptKeepsAPinnedRequestWhenItGetsNoUsableKeyId() {
    for (case, kid) in unusable_key_ids() {
        let ciphertext = answering_kid(&kid).encrypt(b"app-key/abc123", b"hello", b"");
        assert_eq!("app-key/abc123", key_id(&ciphertext.unwrap()), "{case}");
    }
}

#[test]
fn testGenerateDataKeyKeepsAPinnedRequestWhenItGetsNoUsableKeyId() {
    for (case, kid) in unusable_key_ids() {
        let data_key = answering_kid(&kid).generate_data_key(b"app-key/abc123", 32, b"");
        let wrapped = &data_key.unwrap().wrapped;
        assert_eq!("app-key/abc123", key_id(wrapped), "{case}");
    }
}

#[rstest]
#[case::another_key("other/v1", "app-key")]
#[case::another_key_with_a_pinned_request("other/v1", "app-key/v1")]
#[case::another_version("app-key/v2", "app-key/v1")]
fn testEncryptRejectsAKeyIdNamingAnotherKeyOrVersion(
    #[case] reported: &str,
    #[case] requested: &str,
) {
    let kms = kms(single(VAULT, written(reported, "ciphertext")));
    let result = kms.encrypt(requested.as_bytes(), b"hello", b"");
    assert_throws_message(RUNTIME, UNEXPECTED, result);
}

#[rstest]
#[case::another_key("other/v1", "app-key")]
#[case::another_key_with_a_pinned_request("other/v1", "app-key/v1")]
#[case::another_version("app-key/v2", "app-key/v1")]
fn testGenerateDataKeyRejectsAKeyIdNamingAnotherKeyOrVersion(
    #[case] reported: &str,
    #[case] requested: &str,
) {
    let kms = kms(single(VAULT, written(reported, "wrapped")));
    let result = kms.generate_data_key(requested.as_bytes(), 32, b"");
    assert_throws_message(RUNTIME, UNEXPECTED, result);
}

/// `mockClient($kmsResponses, $issuedTokens, …)`: a vault and Azure AD.
/// The requests of both are recorded apart.
struct Azure {
    client: Arc<MockHttpClient>,
    token_requests: Arc<Mutex<usize>>,
    kms_requests: Arc<Mutex<Vec<Request>>>,
}

fn issued(token: &str) -> Arc<MockResponse> {
    ok(format!(r#"{{"access_token":"{token}","expires_in":3600}}"#))
}

fn azure(kms_responses: Vec<Arc<MockResponse>>, tokens: Vec<Arc<MockResponse>>) -> Azure {
    let kms_responses = Mutex::new(kms_responses.into_iter());
    let tokens = Mutex::new(tokens.into_iter());
    let token_requests = Arc::new(Mutex::new(0));
    let kms_requests = Arc::new(Mutex::new(Vec::new()));
    let (count, log) = (Arc::clone(&token_requests), Arc::clone(&kms_requests));
    let (client, _) = mock(VAULT, move |request, _| {
        if request
            .url
            .starts_with("https://login.microsoftonline.com/")
        {
            *count.lock().unwrap() += 1;
            let next = tokens.lock().unwrap().next();
            return next.unwrap_or_else(|| panic!("Unexpected token request."));
        }
        log.lock().unwrap().push(request.clone());
        let next = kms_responses.lock().unwrap().next();
        next.unwrap_or_else(|| panic!("Unexpected KMS request."))
    });
    Azure {
        client,
        token_requests,
        kms_requests,
    }
}

/// A KMS with the tokens of Azure AD.
fn kms_of(client: &Arc<MockHttpClient>) -> AzureKeyVault {
    let client = Arc::clone(client);
    let tokens =
        ClientCredentialsTokenProvider::new(Arc::clone(&client) as _, "tenant", "client", "secret");
    AzureKeyVault::new(client, Arc::new(tokens))
}

impl Azure {
    fn new(kms_responses: Vec<Arc<MockResponse>>, tokens: &[&str]) -> Self {
        azure(
            kms_responses,
            tokens.iter().map(|token| issued(token)).collect(),
        )
    }

    /// The KMS, with the tokens of Azure AD.
    fn kms(&self) -> AzureKeyVault {
        kms_of(&self.client)
    }

    #[track_caller]
    fn assert_counts(&self, token_requests: usize, kms_requests: usize) {
        assert_eq!(token_requests, *self.token_requests.lock().unwrap());
        assert_eq!(kms_requests, self.kms_requests.lock().unwrap().len());
    }

    /// The tokens of the requests to the KMS.
    fn tokens(&self) -> Vec<String> {
        let requests = self.kms_requests.lock().unwrap();
        let token = |request: &Request| {
            let header = request.header("Authorization").unwrap();
            header.strip_prefix("Bearer ").unwrap().to_owned()
        };
        requests.iter().map(token).collect()
    }
}

fn success() -> Arc<MockResponse> {
    written("app-key/v1", "ciphertext")
}

#[test]
fn testRejectedCachedTokenIsRefreshedAndRetried() {
    let answers = vec![
        success(),
        refused(401, "expired token"),
        success(),
        success(),
    ];
    let azure = Azure::new(answers, &["T1", "T2"]);
    let kms = azure.kms();
    for plaintext in ["first", "second", "third"] {
        kms.encrypt(b"app-key", plaintext.as_bytes(), b"").unwrap();
    }
    azure.assert_counts(2, 4);
    assert_eq!(vec!["T1", "T1", "T2", "T2"], azure.tokens());
}

#[test]
fn testInitialTokenTransportFailureIsWrapped() {
    let error = transport_exception("Token endpoint unavailable.");
    let tokens = Tokens::new(vec![Err(error.clone())]);
    let result = AzureKeyVault::new(never(VAULT), tokens).encrypt(b"app-key", b"hello", b"");
    let e = assert_throws(RUNTIME, result);
    assert_eq!(
        PhpString::from("Failed to reach Azure Key Vault."),
        e.message
    );
    assert_eq!(error.message, e.previous.unwrap().message);
}

#[test]
fn testSecondUnauthorizedResponseInvalidatesTheReplacementToken() {
    let answers = vec![
        refused(401, "expired"),
        refused(401, "replacement rejected"),
        success(),
    ];
    let azure = Azure::new(answers, &["T1", "T2", "T3"]);
    let kms = azure.kms();
    let result = kms.encrypt(b"app-key", b"first", b"");
    assert_throws_message(RUNTIME, "(HTTP 401): \"replacement rejected\"", result);
    azure.assert_counts(2, 2);

    kms.encrypt(b"app-key", b"second", b"").unwrap();
    azure.assert_counts(3, 3);
    assert_eq!("T3", azure.tokens()[2]);
}

#[test]
fn testForbiddenResponseAfterRetryKeepsTheReplacementToken() {
    let answers = vec![
        refused(401, "expired"),
        refused(403, "permission denied"),
        refused(403, "permission denied"),
    ];
    let azure = Azure::new(answers, &["T1", "T2"]);
    let kms = azure.kms();
    let message = "(HTTP 403): \"permission denied\"";
    let result = kms.encrypt(b"app-key", b"first", b"");
    assert_throws_message(RUNTIME, message, result);
    azure.assert_counts(2, 2);

    let result = kms.encrypt(b"app-key", b"second", b"");
    assert_throws_message(RUNTIME, message, result);
    azure.assert_counts(2, 3);
    assert_eq!("T2", azure.tokens()[2]);
}

#[rstest]
#[case::forbidden(403)]
#[case::throttled(429)]
#[case::server_error(500)]
fn testOtherHttpErrorsKeepTheCachedToken(#[case] status: i64) {
    let answers = vec![refused(status, "request denied"), success()];
    let azure = Azure::new(answers, &["T1"]);
    let kms = azure.kms();
    let result = kms.encrypt(b"app-key", b"first", b"");
    let message = format!("(HTTP {status}): \"request denied\"");
    assert_throws_message(RUNTIME, &message, result);
    azure.assert_counts(1, 1);

    kms.encrypt(b"app-key", b"second", b"").unwrap();
    azure.assert_counts(1, 2);
    assert_eq!("T1", azure.tokens()[1]);
}

#[test]
fn testReacquiringTheSameRejectedTokenLeavesItUncached() {
    let answers = vec![refused(401, "expired"), success()];
    let azure = Azure::new(answers, &["T1", "T1", "T2"]);
    let kms = azure.kms();
    let result = kms.encrypt(b"app-key", b"first", b"");
    assert_throws_message(RUNTIME, "(HTTP 401): \"expired\"", result);
    azure.assert_counts(2, 1);

    kms.encrypt(b"app-key", b"second", b"").unwrap();
    azure.assert_counts(3, 2);
    assert_eq!("T2", azure.tokens()[1]);
}

#[test]
fn testGenerateDataKeyRetryReusesTheSamePlaintext() {
    let answers = vec![refused(401, "expired"), written("app-key/v1", "wrapped")];
    let azure = Azure::new(answers, &["T1", "T2"]);
    let (client, canceled) = counting_cancels(&azure.client);
    let data_key = kms_of(&client)
        .generate_data_key(b"app-key", 32, b"")
        .unwrap();
    azure.assert_counts(2, 2);
    assert_eq!(vec!["T1", "T2"], azure.tokens());
    assert_eq!(1, *canceled.lock().unwrap());

    let requests = azure.kms_requests.lock().unwrap();
    assert_eq!("POST", requests[0].method);
    assert_eq!("POST", requests[1].method);
    assert_eq!(requests[0].url, requests[1].url);
    assert_eq!(requests[0].body, requests[1].body);
    assert_eq!(
        Some(base64_url_safe::encode(&plaintext(&data_key))),
        requests[0].field("value")
    );
    assert_eq!(
        format!("{VAULT}keys/app-key/wrapkey?api-version=7.4"),
        requests[1].url
    );
}

#[test]
fn testTokenAcquisitionFailureAfterUnauthorizedResponseIsReported() {
    let failure = response(503, r#"{"error":"invalid_client"}"#);
    let azure = azure(vec![refused(401, "expired")], vec![issued("T1"), failure]);
    let result = azure.kms().encrypt(b"app-key", b"hello", b"");
    let message = "Azure AD token request failed (HTTP 503)";
    assert_throws_message(RUNTIME, message, result);
    azure.assert_counts(2, 1);
}

/// The answer to an encryption whose second token request fails.
fn refresh_failure(
    error: php2rs_compatibility_tools::value::Thrown,
) -> php2rs_compatibility_tools::value::Thrown {
    let azure = Azure::new(vec![refused(401, "expired")], &[]);
    let (client, canceled) = counting_cancels(&azure.client);
    let tokens: Arc<dyn TokenProviderInterface> =
        Tokens::new(vec![Ok(PhpString::from("T1")), Err(error)]);
    let result = AzureKeyVault::new(client, tokens).encrypt(b"app-key", b"hello", b"");
    azure.assert_counts(0, 1);
    assert_eq!(1, *canceled.lock().unwrap());
    assert_throws(RUNTIME, result)
}

#[test]
fn testRefreshFailurePropagatesTheOriginalExceptionAndCancelsTheResponse() {
    let error = runtime("Refresh failed.");
    let caught = refresh_failure(error.clone());
    assert_eq!(error.message, caught.message);
    assert_eq!(None, caught.previous);
}

#[test]
fn testReplacementTokenTransportFailureIsWrappedAndCancelsTheResponse() {
    let error = transport_exception("Token endpoint unavailable.");
    let caught = refresh_failure(error.clone());
    assert_eq!(
        PhpString::from("Failed to reach Azure Key Vault."),
        caught.message
    );
    assert_eq!(error.message, caught.previous.unwrap().message);
}

fn from_azure() -> Ciphertext {
    Ciphertext::new("RSA-OAEP-256.CipherFromAzure", "app-key")
}

#[test]
fn testDecryptAfterTokenRefreshStillMasksClientErrors() {
    let answers = vec![refused(401, "expired"), refused(400, "invalid ciphertext")];
    let azure = Azure::new(answers, &["T1", "T2"]);
    let result = azure.kms().decrypt(&from_azure(), b"");
    assert_throws(DECRYPTION_FAILED, result);
    azure.assert_counts(2, 2);
    assert_eq!(vec!["T1", "T2"], azure.tokens());
}

#[test]
fn testDecryptAfterRepeatedUnauthorizedResponsesReportsAuthenticationFailure() {
    let answers = vec![
        refused(401, "expired"),
        refused(401, "replacement rejected"),
    ];
    let azure = Azure::new(answers, &["T1", "T2"]);
    let result = azure.kms().decrypt(&from_azure(), b"");
    let message = "(HTTP 401): \"replacement rejected\"";
    let e = assert_throws_message(RUNTIME, message, result);
    assert!(!is_a(&e, DECRYPTION_FAILED));
    azure.assert_counts(2, 2);
}

#[test]
fn testEncryptPinsSpecificKeyVersion() {
    let (client, requests) = mock(VAULT, |_, _| written("app-key/abc123", "ct"));
    let ciphertext = kms(client).encrypt(b"app-key/abc123", b"hello", b"");
    assert_eq!("app-key/abc123", key_id(&ciphertext.unwrap()));
    assert_eq!(
        format!("{VAULT}keys/app-key/abc123/encrypt?api-version=7.4"),
        requests.one().url
    );
}

#[track_caller]
fn assert_key_id_is_refused(key_id: &str) {
    let result = kms(never(VAULT)).encrypt(key_id.as_bytes(), b"hello", b"");
    let message = "\"<name>\" or \"<name>/<version>\"";
    assert_throws_message(INVALID_ARGUMENT, message, result);
}

#[test]
fn testEncryptRejectsKeyIdWithMoreThanOneSlash() {
    assert_key_id_is_refused("app-key/v1/extra");
}

#[test]
fn testEncryptRejectsAnEmptyKeyName() {
    assert_key_id_is_refused("");
}

#[test]
fn testEncryptRejectsAKeyIdWithAnEmptyVersion() {
    assert_key_id_is_refused("app-key/");
}

#[test]
fn testEncryptRejectsAadOnRsa() {
    let result = kms(never(VAULT)).encrypt(b"app-key", b"hello", AAD);
    assert_throws(UNSUPPORTED_OPERATION, result);
}

/// An answer to an AEAD write.
fn sealed(version: &str) -> Arc<MockResponse> {
    ok(format!(
        r#"{{"kid":"{VAULT}keys/app-key/{version}","value":"CTVAL","iv":"IV","tag":"TAG"}}"#
    ))
}

#[test]
fn testEncryptWithAeadBundlesAlgorithmIvAndTagIntoTheBlob() {
    let (client, requests) = mock(VAULT, |_, _| sealed("v1"));
    let ciphertext = aead(client).encrypt(b"app-key", b"hello", AAD).unwrap();
    assert_eq!("app-key/v1", key_id(&ciphertext));
    assert_eq!("A256GCM.IV.TAG.CTVAL", blob(&ciphertext));
    assert_eq!(
        Some(base64_url_safe::encode(AAD)),
        requests.one().field("aad")
    );
}

#[test]
fn testDecryptRsaSendsTheValueWithoutItsAlgorithmPrefix() {
    let (client, requests) = mock(VAULT, |_, _| opened(b"hello"));
    let plaintext = kms(client).decrypt(&from_azure(), b"").unwrap();
    assert_eq!(b"hello", &*plaintext);
    let value = requests.one().field("value");
    assert_eq!(Some("CipherFromAzure"), value.as_deref());
}

fn aead_ciphertext() -> Ciphertext {
    Ciphertext::new("A256GCM.IV.TAG.CTVAL", "app-key")
}

#[test]
fn testDecryptAeadParsesTheBundledBlob() {
    let (client, requests) = mock(VAULT, |_, _| opened(b"hello"));
    aead(client).decrypt(&aead_ciphertext(), AAD).unwrap();
    let request = requests.one();
    assert_eq!(Some("IV"), request.field("iv").as_deref());
    assert_eq!(Some("TAG"), request.field("tag").as_deref());
    assert_eq!(Some("CTVAL"), request.field("value").as_deref());
    assert_eq!(Some(base64_url_safe::encode(AAD)), request.field("aad"));
}

#[test]
fn testDecryptAeadBlobDoesNotRequireMatchingConfiguredAlgorithm() {
    let (client, requests) = mock(VAULT, |_, _| opened(b"hello"));
    let plaintext = kms(client).decrypt(&aead_ciphertext(), b"").unwrap();
    assert_eq!(b"hello", &*plaintext);
    let request = requests.one();
    assert_eq!(Some("A256GCM"), request.field("alg").as_deref());
    assert_eq!(Some("IV"), request.field("iv").as_deref());
}

#[test]
fn testDecryptRejectsAeadShapedBlobWithUnknownAlgorithm() {
    let ciphertext = Ciphertext::new("CipherBlobWithoutPrefix", "app-key");
    let result = aead(never(VAULT)).decrypt(&ciphertext, b"");
    assert_throws(DECRYPTION_FAILED, result);
}

#[test]
fn testUnwrapDataKeyAlsoAutoDetectsAeadAlgorithm() {
    let (client, requests) = mock(VAULT, |_, _| opened(&[0xcc; 32]));
    let wrapped = Ciphertext::new("A256GCM.IV.TAG.WRAPPED", "app-key");
    kms(client).unwrap_data_key(&wrapped, b"").unwrap();
    let algorithm = requests.one().field("alg");
    assert_eq!(Some("A256GCM"), algorithm.as_deref());
}

#[test]
fn testDecryptOnHttp400IsADecryptionFailure() {
    let body = r#"{"error":{"code":"BadParameter","message":"invalid"}}"#;
    let ciphertext = Ciphertext::new("RSA-OAEP-256.tampered", "app-key");
    let result = kms(single(VAULT, response(400, body))).decrypt(&ciphertext, b"");
    assert_throws(DECRYPTION_FAILED, result);
}

const NO_SUCH_KEY: &str = r#"{"error":{"code":"KeyNotFound","message":"no such key"}}"#;

#[test]
fn testDecryptOnHttp404IsAlsoADecryptionFailure() {
    let ciphertext = Ciphertext::new("RSA-OAEP-256.whatever", "unknown-key");
    let result = kms(single(VAULT, response(404, NO_SUCH_KEY))).decrypt(&ciphertext, b"");
    assert_throws(DECRYPTION_FAILED, result);
}

#[test]
fn testEncryptOnHttp404IsKeyNotFound() {
    let kms = kms(single(VAULT, response(404, NO_SUCH_KEY)));
    let result = kms.encrypt(b"unknown-key", b"hello", b"");
    assert_throws(KEY_NOT_FOUND, result);
}

/// The exception of an encryption that gets `answer`.
#[track_caller]
fn encryption_error(message: &str, answer: Arc<MockResponse>) -> String {
    let result = kms(single(VAULT, answer)).encrypt(b"app-key", b"hello", b"");
    let e = assert_throws_message(RUNTIME, message, result);
    e.message.to_string_lossy().into_owned()
}

#[test]
fn testServerErrorBubblesAsRuntimeException() {
    let body = r#"{"error":{"code":"InternalError","message":"kaboom"}}"#;
    encryption_error("HTTP 500", response(500, body));
}

#[test]
fn testNonJsonErrorBodySurfacesAsRuntimeExceptionWithoutTheBody() {
    let answer = response(503, "<html>load balancer error page</html>");
    assert!(!encryption_error("HTTP 503", answer).contains("<html>"));
}

#[test]
fn testRedirectResponseSurfacesAsRuntimeException() {
    let answer = response(301, "<html>moved</html>");
    assert!(!encryption_error("HTTP 301", answer).contains("<html>"));
}

#[test]
fn testRedirectsAreNotFollowed() {
    let answer = redirection();
    let mut options = PhpArray::new();
    options.insert("max_redirects", Value::Int(20));
    let client = single(VAULT, Arc::clone(&answer)).with_options(options);
    let result = kms(Arc::new(client.unwrap())).encrypt(b"app-key", b"hello", b"");
    assert_throws(RUNTIME, result);
    let options = answer.get_request_options();
    assert_eq!(
        Some(&Value::Int(0)),
        options.get(&Key::from("max_redirects"))
    );
}

#[test]
fn testGenerateDataKeyDrawsLocallyAndCallsWrapKey() {
    let (client, requests) = mock(VAULT, |_, _| written("app-key/v1", "WrappedDek"));
    let data_key = kms(client).generate_data_key(b"app-key", 32, b"").unwrap();
    let request = requests.one();
    assert_eq!(
        format!("{VAULT}keys/app-key/wrapkey?api-version=7.4"),
        request.url
    );
    assert_eq!(Some("RSA-OAEP-256"), request.field("alg").as_deref());
    assert_eq!("app-key/v1", key_id(&data_key.wrapped));
    assert_eq!("RSA-OAEP-256.WrappedDek", blob(&data_key.wrapped));
}

#[test]
fn testAeadDataKeyWrapPinsTheVersionAndUnwrapsAfterRotation() {
    let latest = Latest::new();
    let versions = latest.clone();
    let wrapped = Mutex::new(HashMap::new());
    let (client, requests) = mock(VAULT, move |request, _| {
        let version = versions.addressed(request);
        let mut wrapped = wrapped.lock().unwrap();
        if request.url.contains("/wrapkey?") {
            let answer = sealed(&version);
            wrapped.insert(version, request.field("value").unwrap());
            return answer;
        }
        wrapped.get(&version).map_or_else(
            || refused(400, "the wrapped key was produced by another key version"),
            |value| ok(format!(r#"{{"value":"{value}"}}"#)),
        )
    });
    let kms = kms(client)
        .with_algorithms("RSA-OAEP-256", "A256GCM")
        .unwrap();
    let data_key = kms.generate_data_key(b"app-key", 32, AAD).unwrap();
    latest.rotate();
    let unwrapped = kms.unwrap_data_key(&data_key.wrapped, AAD).unwrap();
    assert_eq!("A256GCM.IV.TAG.CTVAL", blob(&data_key.wrapped));
    assert_eq!(plaintext(&data_key), plaintext(&unwrapped));

    let requests = requests.all();
    assert_eq!(
        format!("{VAULT}keys/app-key/wrapkey?api-version=7.4"),
        requests[0].url
    );
    assert_eq!(
        format!("{VAULT}keys/app-key/v1/unwrapkey?api-version=7.4"),
        requests[1].url
    );
    assert_eq!(Some("A256GCM"), requests[0].field("alg").as_deref());
    let aad = base64_url_safe::encode(AAD);
    assert_eq!(Some(&*aad), requests[0].field("aad").as_deref());
    let body =
        format!(r#"{{"alg":"A256GCM","iv":"IV","tag":"TAG","value":"CTVAL","aad":"{aad}"}}"#);
    assert_eq!(decoded(&body), requests[1].json());
}

#[test]
fn testWrapDataKeyCallsWrapKeyUnderTheWrapAlgorithm() {
    let (client, requests) = mock(VAULT, |request, _| {
        if request.url.contains("/wrapkey?") {
            written("app-key/v1", "WrappedDek")
        } else {
            opened(&[0xab; 32])
        }
    });
    let kms = kms(client)
        .with_algorithms("A256GCM", "RSA-OAEP-256")
        .unwrap();
    let wrapped = kms.wrap_data_key(b"app-key", &[0xab; 32], b"").unwrap();
    kms.unwrap_data_key(&wrapped, b"").unwrap();
    assert_eq!("app-key/v1", key_id(&wrapped));
    assert_eq!("RSA-OAEP-256.WrappedDek", blob(&wrapped));

    let requests = requests.all();
    assert_eq!(
        format!("{VAULT}keys/app-key/wrapkey?api-version=7.4"),
        requests[0].url
    );
    let value = base64_url_safe::encode(&[0xab; 32]);
    let body = format!(r#"{{"alg":"RSA-OAEP-256","value":"{value}"}}"#);
    assert_eq!(decoded(&body), requests[0].json());
    // the key is unwrapped with the algorithm that wrapped it, and not
    // with the one of an encryption
    assert_eq!(
        format!("{VAULT}keys/app-key/v1/unwrapkey?api-version=7.4"),
        requests[1].url
    );
    let body = r#"{"alg":"RSA-OAEP-256","value":"WrappedDek"}"#;
    assert_eq!(decoded(body), requests[1].json());
}

#[test]
fn testWrapDataKeyRejectsAadOnRsa() {
    let result = kms(never(VAULT)).wrap_data_key(b"app-key", &[0xab; 32], AAD);
    assert_throws(UNSUPPORTED_OPERATION, result);
}

#[test]
fn testGenerateDataKeyRejectsTooShortLengths() {
    let result = kms(never(VAULT)).generate_data_key(b"app-key", 8, b"");
    assert_throws(INVALID_ARGUMENT, result);
}

#[test]
fn testUnwrapDataKeyDecodesPlaintext() {
    let kms = kms(single(VAULT, opened(&[0xab; 32])));
    let wrapped = Ciphertext::new("RSA-OAEP-256.WrappedDek", "app-key");
    let data_key = kms.unwrap_data_key(&wrapped, b"").unwrap();
    assert_eq!(vec![0xab; 32], plaintext(&data_key));
}

/// `provideMalformedKeyIds()`.
fn malformed_key_ids() -> [String; 6] {
    let long = "a".repeat(128);
    ["a/b/c", "", "app-key/", "../secrets", &long, "app_key"].map(String::from)
}

#[test]
fn testDecryptRejectsAMalformedKeyIdAsADecryptionFailure() {
    for key_id in malformed_key_ids() {
        let ciphertext = Ciphertext::new("blob", key_id);
        let result = kms(never(VAULT)).decrypt(&ciphertext, b"");
        assert_throws(DECRYPTION_FAILED, result);
    }
}

#[test]
fn testUnwrapDataKeyRejectsAMalformedKeyIdAsADecryptionFailure() {
    for key_id in malformed_key_ids() {
        let wrapped = Ciphertext::new("blob", key_id);
        let result = kms(never(VAULT)).unwrap_data_key(&wrapped, b"");
        assert_throws(DECRYPTION_FAILED, result);
    }
}

#[test]
fn testTransportErrorWhileReadingTheBodySurfacesAsRuntimeException() {
    let ciphertext = Ciphertext::new("RSA-OAEP-256.blob", "app-key");
    let result = kms(single(VAULT, cut(200, "{\"val"))).decrypt(&ciphertext, b"");
    assert_throws_message(RUNTIME, "HTTP 200", result);
}

#[test]
fn testTransportErrorWhileReadingAnErrorBodySurfacesAsRuntimeException() {
    encryption_error("HTTP 500", cut(500, "{\"err"));
}

#[test]
fn testArrayValuedErrorMessageIsReportedAsUnknown() {
    let answer = response(403, r#"{"error":{"message":["a"]}}"#);
    encryption_error("(HTTP 403): \"unknown error\"", answer);
}
