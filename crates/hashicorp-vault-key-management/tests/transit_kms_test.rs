//! Port of Symfony\Component\KeyManagement\Bridge\HashiCorpVault\Tests\TransitKmsTest.php.
//!
//! Upstream: symfony/hashicorp-vault-key-management Tests/TransitKmsTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpString, Value, base64};
use php2rs_rustfony_hashicorp_vault_key_management::{StaticTokenProvider, TransitKms};
use rstest::rstest;
use symfony_http_client::{HttpClientInterface as _, MockHttpClient, MockResponse};
use symfony_key_management::exception::{
    DECRYPTION_FAILED, INVALID_ARGUMENT, KEY_NOT_FOUND, RUNTIME, UNSUPPORTED_OPERATION, is_a,
    runtime,
};
use symfony_key_management::{
    Ciphertext, DataKeyGeneratorInterface as _, DecrypterInterface as _, EncrypterInterface as _,
};

use crate::support::{
    Requests, Tokens, assert_throws, assert_throws_message, counting_cancels, cut, decoded, mock,
    never, ok, plaintext, redirection, response, sequence, single, transport_exception, unbuffered,
};

const VAULT: &str = "https://vault.local/v1/";
const INVALID_TOKEN_BODY: &str =
    r#"{"errors":["2 errors occurred:\n\t* permission denied\n\t* invalid token\n\n"]}"#;
const PREFIX: &str = "symfony/key-management/hashicorp-vault/transit/v1\0";

fn kms(client: Arc<MockHttpClient>) -> TransitKms {
    TransitKms::new(client, Arc::new(StaticTokenProvider::new("t")))
}

fn encrypted(blob: &str) -> Arc<MockResponse> {
    ok(format!(r#"{{"data":{{"ciphertext":"{blob}"}}}}"#))
}

fn decrypted(plaintext: &[u8]) -> Arc<MockResponse> {
    let plaintext = base64::encode(plaintext);
    ok(format!(r#"{{"data":{{"plaintext":"{plaintext}"}}}}"#))
}

/// A data key of bytes 0xAA.
fn data_key(blob: &str) -> Arc<MockResponse> {
    let plaintext = base64::encode(&[0xaa; 32]);
    ok(format!(
        r#"{{"data":{{"plaintext":"{plaintext}","ciphertext":"{blob}"}}}}"#
    ))
}

fn derived(is_derived: bool) -> Arc<MockResponse> {
    ok(format!(r#"{{"data":{{"derived":{is_derived}}}}}"#))
}

fn app(blob: &str) -> Ciphertext {
    Ciphertext::new(blob, "app")
}

/// `base64_encode(PREFIX.$aad)`.
fn context(aad: &str) -> String {
    base64::encode([PREFIX, aad].concat().as_bytes())
}

fn contexts(requests: &Requests) -> Vec<String> {
    requests
        .all()
        .iter()
        .filter(|request| request.method == "POST")
        .map(|request| request.field("context").unwrap())
        .collect()
}

fn key_reads(requests: &Requests) -> usize {
    let urls = requests.urls();
    urls.iter().filter(|url| url.contains("/keys/")).count()
}

#[test]
fn testEncryptSendsBase64PlaintextAndReturnsTheVaultBlob() {
    let (client, requests) = mock(VAULT, |_, _| encrypted("vault:v1:abc"));
    let kms = TransitKms::new(client, Arc::new(StaticTokenProvider::new("s.token")));
    let ciphertext = kms.encrypt(b"app", b"hello", b"").unwrap();
    assert_eq!(app("vault:v1:abc"), ciphertext);

    let request = requests.one();
    assert_eq!("POST", request.method);
    assert_eq!("https://vault.local/v1/transit/encrypt/app", request.url);
    let expected = format!(r#"{{"plaintext":"aGVsbG8=","context":"{}"}}"#, context(""));
    assert_eq!(decoded(&expected), request.json());
    assert_eq!(Some("s.token"), request.header("X-Vault-Token"));
}

#[test]
fn testEncryptPrefixesAadBeforeEncodingTheContext() {
    let (client, requests) = mock(VAULT, |request, _| {
        if request.url.contains("/keys/") {
            derived(true)
        } else {
            encrypted("vault:v1:x")
        }
    });
    kms(client)
        .encrypt(b"app", b"hello", b"opaque-aad")
        .unwrap();
    assert_eq!(vec![context("opaque-aad")], contexts(&requests));
}

/// `contextBoundKms()`: a Vault whose keys are derived. A ciphertext is
/// the number of its context and plaintext.
fn context_bound_kms() -> TransitKms {
    let ciphertexts = Mutex::new(Vec::<(String, String)>::new());
    let (client, _) = mock(VAULT, move |request, _| {
        if request.url.contains("/keys/") {
            return derived(true);
        }
        let context = request.field("context").unwrap();
        let mut ciphertexts = ciphertexts.lock().unwrap();
        if request.url.contains("/decrypt/") {
            let blob = request.field("ciphertext").unwrap();
            let number: usize = blob.strip_prefix("vault:v1:").unwrap().parse().unwrap();
            let (bound, plaintext) = &ciphertexts[number];
            return if *bound == context {
                ok(format!(r#"{{"data":{{"plaintext":"{plaintext}"}}}}"#))
            } else {
                response(
                    400,
                    r#"{"errors":["cipher: message authentication failed"]}"#,
                )
            };
        }
        let plaintext = request
            .field("plaintext")
            .unwrap_or_else(|| base64::encode(&[0xaa; 32]));
        let blob = format!("vault:v1:{}", ciphertexts.len());
        let body = format!(r#"{{"data":{{"ciphertext":"{blob}","plaintext":"{plaintext}"}}}}"#);
        ciphertexts.push((context, plaintext));
        ok(body)
    });
    kms(client)
}

const LABEL: &[u8] = b"symfony/key-management/hashicorp-vault/transit/v1";
const LABEL_NUL: &[u8] = b"symfony/key-management/hashicorp-vault/transit/v1\0";

#[rstest]
#[case::fallback_to_empty(LABEL, b"")]
#[case::empty_to_fallback(b"", LABEL)]
#[case::prefix_to_empty(LABEL_NUL, b"")]
#[case::empty_to_prefix(b"", LABEL_NUL)]
#[case::binary_to_prefix(
    b"\0\xFF",
    b"symfony/key-management/hashicorp-vault/transit/v1\0\0\xFF"
)]
#[case::prefix_to_binary(
    b"symfony/key-management/hashicorp-vault/transit/v1\0\0\xFF",
    b"\0\xFF"
)]
#[case::nul_suffix(b"tenant", b"tenant\0")]
#[case::zero_to_empty(b"0", b"")]
fn testDecryptionRequiresTheSameAad(#[case] aad: &[u8], #[case] other_aad: &[u8]) {
    let kms = context_bound_kms();
    let ciphertext = kms.encrypt(b"app", b"hello", aad).unwrap();
    assert_eq!(b"hello", &*kms.decrypt(&ciphertext, aad).unwrap());
    assert_throws(DECRYPTION_FAILED, kms.decrypt(&ciphertext, other_aad));
}

#[rstest]
#[case::fallback_to_empty(LABEL, b"")]
#[case::empty_to_fallback(b"", LABEL)]
#[case::prefix_to_empty(LABEL_NUL, b"")]
#[case::empty_to_prefix(b"", LABEL_NUL)]
#[case::binary_to_prefix(
    b"\0\xFF",
    b"symfony/key-management/hashicorp-vault/transit/v1\0\0\xFF"
)]
#[case::prefix_to_binary(
    b"symfony/key-management/hashicorp-vault/transit/v1\0\0\xFF",
    b"\0\xFF"
)]
#[case::nul_suffix(b"tenant", b"tenant\0")]
#[case::zero_to_empty(b"0", b"")]
fn testUnwrappingRequiresTheSameAad(#[case] aad: &[u8], #[case] other_aad: &[u8]) {
    let kms = context_bound_kms();
    let data_key = kms.generate_data_key(b"app", 32, aad).unwrap();
    let unwrapped = kms.unwrap_data_key(&data_key.wrapped, aad).unwrap();
    assert_eq!(plaintext(&data_key), plaintext(&unwrapped));
    let result = kms.unwrap_data_key(&data_key.wrapped, other_aad);
    assert_throws(DECRYPTION_FAILED, result);
}

#[test]
fn testAadOnADerivedKeyIsAcceptedAndTheKeyIsReadOnce() {
    let (client, requests) = mock(VAULT, |request, _| {
        if request.url.contains("/keys/") {
            derived(true)
        } else if request.url.contains("/decrypt/") {
            decrypted(b"hello")
        } else {
            encrypted("vault:v1:x")
        }
    });
    let kms = kms(client);
    let ciphertext = kms.encrypt(b"app", b"hello", b"opaque-aad").unwrap();
    kms.decrypt(&ciphertext, b"opaque-aad").unwrap();
    let sent: Vec<_> = requests
        .all()
        .into_iter()
        .map(|request| format!("{} {}", request.method, request.url))
        .collect();
    assert_eq!(
        vec![
            "GET https://vault.local/v1/transit/keys/app",
            "POST https://vault.local/v1/transit/encrypt/app",
            "POST https://vault.local/v1/transit/decrypt/app",
        ],
        sent
    );
}

#[test]
fn testAadOnANonDerivedKeyIsRefused() {
    let kms = kms(single(VAULT, derived(false)));
    let result = kms.encrypt(b"app", b"hello", b"opaque-aad");
    assert_throws_message(UNSUPPORTED_OPERATION, "derived", result);
}

#[test]
fn testEmptyAadNeverTriggersTheKeyRead() {
    let (client, requests) = mock(VAULT, |_, _| encrypted("vault:v1:x"));
    kms(client).encrypt(b"app", b"hello", b"").unwrap();
    assert_eq!(
        "https://vault.local/v1/transit/encrypt/app",
        requests.one().url
    );
}

#[test]
fn testUnknownKeyOnTheAadCheckSurfacesAsKeyNotFoundOnEncrypt() {
    let kms = kms(single(VAULT, response(404, "")));
    let result = kms.encrypt(b"missing", b"hello", b"opaque-aad");
    assert_throws(KEY_NOT_FOUND, result);
}

#[test]
fn testUnknownKeyOnTheAadCheckStaysMaskedOnDecrypt() {
    let kms = kms(single(VAULT, response(404, "")));
    let result = kms.decrypt(&Ciphertext::new("vault:v1:x", "missing"), b"opaque-aad");
    assert_throws(DECRYPTION_FAILED, result);
}

#[test]
fn testDecryptDecodesPlaintext() {
    let kms = kms(single(VAULT, decrypted(b"hello")));
    let plaintext = kms.decrypt(&app("vault:v1:abc"), b"").unwrap();
    assert_eq!(b"hello", &*plaintext);
}

#[test]
fn testDecryptOnHttp400IsADecryptionFailure() {
    let answer = response(400, r#"{"errors":["invalid ciphertext"]}"#);
    let result = kms(single(VAULT, answer)).decrypt(&app("vault:v1:tampered"), b"");
    assert_throws(DECRYPTION_FAILED, result);
}

#[test]
fn testDecryptOnHttp500IsNotASilentDecryptionFailure() {
    let answer = response(500, r#"{"errors":["internal"]}"#);
    let result = kms(single(VAULT, answer)).decrypt(&app("vault:v1:x"), b"");
    assert_throws_message(RUNTIME, "HTTP 500", result);
}

#[rstest]
#[case::unauthorized(401, "permission denied")]
#[case::forbidden(403, "permission denied")]
#[case::rate_limited(429, "rate limit exceeded")]
fn testDecryptDoesNotMaskAuthOrQuotaErrors(#[case] status: i64, #[case] message: &str) {
    let answer = response(status, format!(r#"{{"errors":["{message}"]}}"#));
    let result = kms(single(VAULT, answer)).decrypt(&app("vault:v1:x"), b"");
    assert_throws_message(RUNTIME, &format!("HTTP {status}"), result);
}

#[test]
fn testHttp404OnEncryptSurfacesAsKeyNotFound() {
    let kms = kms(single(VAULT, response(404, "")));
    assert_throws(KEY_NOT_FOUND, kms.encrypt(b"missing", b"hello", b""));
}

#[test]
fn testHttp404OnDecryptIsMaskedAsDecryptionFailure() {
    let kms = kms(single(VAULT, response(404, "")));
    let result = kms.decrypt(&Ciphertext::new("vault:v1:x", "missing"), b"");
    assert_throws(DECRYPTION_FAILED, result);
}

#[track_caller]
fn an_html_error_shows_only_the_status(status: i64, body: &'static str) {
    let result = kms(single(VAULT, response(status, body))).encrypt(b"app", b"hello", b"");
    let e = assert_throws_message(RUNTIME, &format!("HTTP {status}"), result);
    assert!(!e.message.to_string_lossy().contains("<html>"));
}

#[test]
fn testNonJsonErrorBodySurfacesAsRuntimeExceptionWithoutTheBody() {
    an_html_error_shows_only_the_status(503, "<html>load balancer error page</html>");
}

#[test]
fn testRedirectResponseSurfacesAsRuntimeException() {
    an_html_error_shows_only_the_status(301, "<html>moved</html>");
}

#[test]
fn testRedirectsAreNotFollowed() {
    let answer = redirection();
    let client = single(VAULT, Arc::clone(&answer));
    let mut options = php2rs_compatibility_tools::value::PhpArray::new();
    options.insert("max_redirects", Value::Int(20));
    let client = Arc::new(client.with_options(options).unwrap());
    assert_throws(RUNTIME, kms(client).encrypt(b"app", b"hello", b""));
    let options = answer.get_request_options();
    assert_eq!(
        Some(&Value::Int(0)),
        options.get(&Key::from("max_redirects"))
    );
}

#[test]
fn testGenerateDataKeyReturnsBothPlaintextAndWrapped() {
    let (client, requests) = mock(VAULT, |_, _| data_key("vault:v1:wrapped-dek"));
    let data_key = kms(client).generate_data_key(b"app", 32, b"").unwrap();

    let request = requests.one();
    assert_eq!(
        "https://vault.local/v1/transit/datakey/plaintext/app",
        request.url
    );
    let expected = format!(r#"{{"bits":256,"context":"{}"}}"#, context(""));
    assert_eq!(decoded(&expected), request.json());
    assert_eq!(app("vault:v1:wrapped-dek"), data_key.wrapped);
    assert_eq!(vec![0xaa; 32], plaintext(&data_key));
}

#[test]
fn testEveryPathBindsTheSameContextWhenTheCallerBindsNothing() {
    let (client, requests) = mock(VAULT, |_, _| data_key("vault:v1:wrapped"));
    let kms = kms(client);
    let wrapped = app("vault:v1:wrapped");
    kms.encrypt(b"app", b"hello", b"").unwrap();
    kms.decrypt(&wrapped, b"").unwrap();
    kms.generate_data_key(b"app", 32, b"").unwrap();
    kms.wrap_data_key(b"app", &[0xaa; 32], b"").unwrap();
    kms.unwrap_data_key(&wrapped, b"").unwrap();
    // a data key wrapped on one path is wrapped again on another one, so
    // all five must bind the same context
    assert_eq!(vec![context(""); 5], contexts(&requests));
}

#[test]
fn testTheDataKeyPathBindsAContextTheWrapAndTheUnwrapShare() {
    let (client, requests) = mock(VAULT, |_, _| data_key("vault:v1:wrapped-dek"));
    let kms = kms(client);
    let data_key = kms.generate_data_key(b"app", 32, b"").unwrap();
    kms.unwrap_data_key(&data_key.wrapped, b"").unwrap();
    // the configuration of the key is not read, so no policy has to
    // permit it
    let urls = requests.urls();
    assert_eq!(2, urls.len());
    assert!(urls[0].contains("/datakey/plaintext/app"));
    assert!(urls[1].contains("/decrypt/app"));
    let contexts = contexts(&requests);
    assert_eq!(contexts[0], contexts[1]);
}

#[track_caller]
fn an_aad_on_the_data_key_path_is_bound(aad: &str) {
    let (client, requests) = mock(VAULT, |request, _| {
        if request.url.contains("/keys/") {
            derived(true)
        } else {
            data_key("vault:v1:wrapped-dek")
        }
    });
    let kms = kms(client);
    let data_key = kms.generate_data_key(b"app", 32, aad.as_bytes()).unwrap();
    kms.unwrap_data_key(&data_key.wrapped, aad.as_bytes())
        .unwrap();
    assert_eq!(vec![context(aad); 2], contexts(&requests));
    assert_eq!(1, key_reads(&requests));
}

#[test]
fn testAFalsyAadOnTheDataKeyPathIsStillAuthenticated() {
    an_aad_on_the_data_key_path_is_bound("0");
}

#[test]
fn testAnAadOnTheDataKeyPathUsesTheSameFraming() {
    an_aad_on_the_data_key_path_is_bound("tenant-a");
}

#[test]
fn testGenerateDataKeyRejectsUnsupportedLengths() {
    let result = kms(never(VAULT)).generate_data_key(b"app", 24, b"");
    assert_throws(INVALID_ARGUMENT, result);
}

#[rstest]
#[case::of_128_bits(16, 128)]
#[case::of_256_bits(32, 256)]
#[case::of_512_bits(64, 512)]
fn testGenerateDataKeyAcceptsAllVaultSupportedLengths(#[case] length: i64, #[case] bits: i64) {
    let (client, requests) = mock(VAULT, |_, _| data_key("vault:v1:wrapped"));
    kms(client).generate_data_key(b"app", length, b"").unwrap();
    let body = requests.one().json();
    assert_eq!(Some(&Value::Int(bits)), body.get(&Key::from("bits")));
}

#[test]
fn testWrapDataKeyRoutesThroughEncrypt() {
    let (client, requests) = mock(VAULT, |_, _| encrypted("vault:v1:wrapped"));
    let wrapped = kms(client).wrap_data_key(b"app", &[0xcc; 32], b"");
    let request = requests.one();
    assert_eq!("https://vault.local/v1/transit/encrypt/app", request.url);
    let expected = format!(
        r#"{{"plaintext":"{}","context":"{}"}}"#,
        base64::encode(&[0xcc; 32]),
        context("")
    );
    assert_eq!(decoded(&expected), request.json());
    assert_eq!(app("vault:v1:wrapped"), wrapped.unwrap());
}

#[test]
fn testUnwrapDataKeyRoutesThroughDecrypt() {
    let (client, requests) = mock(VAULT, |_, _| decrypted(&[0xcc; 32]));
    let wrapped = app("vault:v1:wrapped");
    let data_key = kms(client).unwrap_data_key(&wrapped, b"").unwrap();
    assert_eq!(
        "https://vault.local/v1/transit/decrypt/app",
        requests.one().url
    );
    assert_eq!(vec![0xcc; 32], plaintext(&data_key));
    assert_eq!(wrapped, data_key.wrapped);
}

#[test]
fn testCustomMountPointAndNamespace() {
    let (client, requests) = mock(VAULT, |_, _| encrypted("vault:v1:x"));
    let kms = kms(client)
        .with_mount_point("kms-transit")
        .with_namespace(Some(PhpString::from("tenant-acme")));
    kms.encrypt(b"app", b"hello", b"").unwrap();
    let request = requests.one();
    assert_eq!(
        "https://vault.local/v1/kms-transit/encrypt/app",
        request.url
    );
    assert_eq!(Some("tenant-acme"), request.header("X-Vault-Namespace"));
}

#[test]
fn testNestedMountPointKeepsItsSlashes() {
    let (client, requests) = mock(VAULT, |_, _| encrypted("vault:v1:x"));
    let kms = kms(client).with_mount_point("kms/transit");
    kms.encrypt(b"app", b"hello", b"").unwrap();
    assert_eq!(
        "https://vault.local/v1/kms/transit/encrypt/app",
        requests.one().url
    );
}

#[test]
fn testKeyIdIsUrlEncoded() {
    let (client, requests) = mock(VAULT, |_, _| encrypted("vault:v1:x"));
    kms(client)
        .encrypt(b"keys/with/slashes", b"hello", b"")
        .unwrap();
    let url = requests.one().url;
    assert!(url.contains("/encrypt/keys%2Fwith%2Fslashes"), "{url}");
}

#[test]
fn testMalformedSuccessResponseIsAClearRuntimeError() {
    let kms = kms(single(VAULT, ok(r#"{"data":{"unexpected":true}}"#)));
    let result = kms.encrypt(b"app", b"hello", b"");
    assert_throws_message(RUNTIME, "malformed", result);
}

#[test]
fn testAStringDataFieldIsAClearRuntimeError() {
    let kms = kms(single(VAULT, ok(r#"{"data":"x"}"#)));
    let result = kms.decrypt(&app("vault:v1:abc"), b"");
    assert_throws_message(RUNTIME, "malformed", result);
}

#[test]
fn testOnlyStringErrorEntriesAreReported() {
    let answer = response(403, r#"{"errors":[["nested"],"permission denied"]}"#);
    let result = kms(single(VAULT, answer)).decrypt(&app("vault:v1:x"), b"");
    assert_throws_message(RUNTIME, "(HTTP 403): \"permission denied\"", result);
}

#[test]
fn testTransportErrorWhileReadingTheBodySurfacesAsRuntimeException() {
    let kms = kms(single(VAULT, cut(200, "{\"dat")));
    let result = kms.decrypt(&app("vault:v1:abc"), b"");
    assert_throws_message(RUNTIME, "HTTP 200", result);
}

#[test]
fn testTransportErrorWhileReadingAnErrorBodySurfacesAsRuntimeException() {
    let kms = kms(single(VAULT, cut(500, "{\"err")));
    let result = kms.encrypt(b"app", b"hello", b"");
    assert_throws_message(RUNTIME, "HTTP 500", result);
}

#[test]
fn testInvalidTokenIsRefreshedAndRetried() {
    let tokens = Tokens::of(&["expired", "fresh"]);
    let (client, requests) = mock(VAULT, |request, _| {
        if request.header("X-Vault-Token") == Some("expired") {
            response(403, INVALID_TOKEN_BODY)
        } else {
            encrypted("vault:v1:x")
        }
    });
    let kms = TransitKms::new(client, Arc::clone(&tokens) as _);
    let ciphertext = kms.encrypt(b"app", b"hello", b"").unwrap();
    assert_eq!(app("vault:v1:x"), ciphertext);
    let sent: Vec<_> = requests
        .all()
        .iter()
        .map(|request| request.header("X-Vault-Token").unwrap().to_owned())
        .collect();
    assert_eq!(vec!["expired", "fresh"], sent);
    assert_eq!(vec!["expired"], tokens.invalidated());
}

#[test]
fn testPermissionDeniedWithoutInvalidTokenIsNotRetried() {
    let tokens = Tokens::of(&["valid", "unused"]);
    let body = r#"{"errors":["1 error occurred:\n\t* permission denied\n\n"]}"#;
    let (client, requests) = sequence(VAULT, vec![response(403, body)]);
    let kms = TransitKms::new(client, Arc::clone(&tokens) as _);
    let result = kms.encrypt(b"app", b"hello", b"opaque-aad");
    let e = assert_throws_message(RUNTIME, "HTTP 403", result);
    assert!(e.message.to_string_lossy().contains("permission denied"));
    assert_eq!(1, requests.count());
    assert_eq!(Vec::<String>::new(), tokens.invalidated());
}

#[test]
fn testUnauthorizedIsNotRetried() {
    let tokens = Tokens::of(&["valid", "unused"]);
    let client = single(VAULT, response(401, r#"{"errors":["invalid token"]}"#));
    let kms = TransitKms::new(client, Arc::clone(&tokens) as _);
    let result = kms.encrypt(b"app", b"hello", b"");
    assert_throws_message(RUNTIME, "HTTP 401", result);
    assert_eq!(Vec::<String>::new(), tokens.invalidated());
}

#[test]
fn testInvalidReplacementTokenIsInvalidatedAndReported() {
    let tokens = Tokens::of(&["expired", "also-expired"]);
    let rejected = || response(403, INVALID_TOKEN_BODY);
    let (client, requests) = sequence(VAULT, vec![rejected(), rejected()]);
    let kms = TransitKms::new(client, Arc::clone(&tokens) as _);
    let result = kms.decrypt(&app("vault:v1:x"), b"");
    let e = assert_throws_message(RUNTIME, "invalid token", result);
    assert!(!is_a(&e, DECRYPTION_FAILED));
    assert_eq!(2, requests.count());
    assert_eq!(vec!["expired", "also-expired"], tokens.invalidated());
}

#[test]
fn testReacquiringTheSameRejectedTokenIsNotRetriedAndLeavesItUncached() {
    let tokens = Tokens::of(&["stale", "stale"]);
    let (client, requests) = sequence(VAULT, vec![response(403, INVALID_TOKEN_BODY)]);
    let kms = TransitKms::new(client, Arc::clone(&tokens) as _);
    let result = kms.encrypt(b"app", b"hello", b"");
    assert_throws_message(RUNTIME, "HTTP 403", result);
    assert_eq!(1, requests.count());
    assert_eq!(vec!["stale", "stale"], tokens.invalidated());
}

const PERMISSION_DENIED_BODY: &str = r#"{"errors":["permission denied"]}"#;
const INVALID_TOKEN: &str = "2 errors occurred:\n\t* permission denied\n\t* invalid token\n\n";

#[rstest]
#[case::permission_denied(&["valid"], &[PERMISSION_DENIED_BODY], "permission denied")]
#[case::permission_denied_with_the_new_token(
    &["expired", "fresh"],
    &[INVALID_TOKEN_BODY, PERMISSION_DENIED_BODY],
    "permission denied"
)]
#[case::invalid_new_token(
    &["expired", "also-expired"],
    &[INVALID_TOKEN_BODY, INVALID_TOKEN_BODY],
    INVALID_TOKEN
)]
#[case::same_token_reacquired(&["stale", "stale"], &[INVALID_TOKEN_BODY], INVALID_TOKEN)]
fn testForbiddenErrorsAreReportedByAnUnbufferedClient(
    #[case] tokens: &[&str],
    #[case] bodies: &[&str],
    #[case] message: &str,
) {
    let answers = bodies.iter().map(|body| response(403, *body)).collect();
    let (client, _) = sequence(VAULT, answers);
    let kms = TransitKms::new(unbuffered(&client), Tokens::of(tokens));
    let result = kms.encrypt(b"app", b"hello", b"");
    let message = format!("Vault request failed (HTTP 403): \"{message}\".");
    assert_throws_message(RUNTIME, &message, result);
}

#[test]
fn testTheKeyReadOfTheAadPreflightIsRetriedToo() {
    let answers = vec![response(403, INVALID_TOKEN_BODY), derived(false)];
    let (client, _) = sequence(VAULT, answers);
    let kms = TransitKms::new(client, Tokens::of(&["expired", "fresh"]));
    let result = kms.encrypt(b"app", b"hello", b"opaque-aad");
    assert_throws(UNSUPPORTED_OPERATION, result);
}

#[test]
fn testRefreshFailurePropagatesAndCancelsTheResponse() {
    let error = runtime("Login failed.");
    let tokens = Tokens::new(vec![Ok(PhpString::from("expired")), Err(error.clone())]);
    let client = single(VAULT, response(403, INVALID_TOKEN_BODY));
    let (client, canceled) = counting_cancels(&client);
    let result = TransitKms::new(client, tokens).encrypt(b"app", b"hello", b"");
    let e = assert_throws(RUNTIME, result);
    assert_eq!(error.message, e.message);
    assert_eq!(None, e.previous);
    assert_eq!(1, *canceled.lock().unwrap());
}

#[test]
fn testTokenProviderTransportFailureIsWrapped() {
    let tokens = Tokens::new(vec![Err(transport_exception("Vault unavailable."))]);
    let result = TransitKms::new(never(VAULT), tokens).encrypt(b"app", b"hello", b"");
    assert_throws_message(RUNTIME, "Failed to reach Vault.", result);
}
