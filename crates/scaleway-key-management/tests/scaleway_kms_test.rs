//! Port of Symfony\Component\KeyManagement\Bridge\Scaleway\Tests\ScalewayKmsTest.php.
//!
//! Upstream: symfony/scaleway-key-management Tests/ScalewayKmsTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, base64};
use php2rs_rustfony_scaleway_key_management::ScalewayKms;
use rstest::rstest;
use symfony_http_client::mock_http_client::MockHttpClient;
use symfony_http_client::response::mock_response::MockResponse;
use symfony_key_management::exception::{
    DECRYPTION_FAILED, INVALID_ARGUMENT, KEY_NOT_FOUND, RUNTIME,
};
use symfony_key_management::{
    Ciphertext, DataKeyGeneratorInterface as _, DecrypterInterface as _, EncrypterInterface as _,
};

use crate::support::{
    assert_throws, assert_throws_message, decoded, mock, never, ok, plaintext, response, single,
};

const BASE_URI: &str = "https://api.scaleway.com/key-manager/v1alpha1/regions/fr-par/";
const KEY_ID: &str = "11111111-2222-3333-4444-555555555555";
const KEY: &[u8] = KEY_ID.as_bytes();

fn kms(client: Arc<MockHttpClient>) -> ScalewayKms {
    ScalewayKms::new(client, "scw-secret")
}

fn ciphertext(blob: &str) -> Ciphertext {
    Ciphertext::new(blob, KEY)
}

fn encrypted(blob: &str) -> Arc<MockResponse> {
    ok(format!(r#"{{"key_id":"{KEY_ID}","ciphertext":"{blob}"}}"#))
}

fn decrypted(plaintext: &[u8]) -> Arc<MockResponse> {
    let plaintext = base64::encode(plaintext);
    ok(format!(
        r#"{{"key_id":"{KEY_ID}","plaintext":"{plaintext}","ciphertext":null}}"#
    ))
}

/// `$body === $expected`.
fn fields(pairs: &[(&str, &str)]) -> PhpArray {
    PhpArray::from_iter(
        pairs
            .iter()
            .map(|(name, value)| (*name, Value::from(*value))),
    )
}

#[test]
fn testEncryptSendsBase64PlaintextAndReturnsTheScalewayBlob() {
    let (client, requests) = mock(BASE_URI, |_, _| encrypted("c2NhbGV3YXk="));
    let ciphertext = kms(client).encrypt(KEY, b"hello", b"").unwrap();
    assert_eq!(KEY, ciphertext.key_id.as_bytes());
    assert_eq!(b"c2NhbGV3YXk=", ciphertext.blob.as_bytes());

    let request = requests.one();
    assert_eq!("POST", request.method);
    assert_eq!(format!("{BASE_URI}keys/{KEY_ID}/encrypt"), request.url);
    assert_eq!(fields(&[("plaintext", "aGVsbG8=")]), request.json());
    assert_eq!(Some("scw-secret"), request.header("X-Auth-Token"));
}

#[test]
fn testDecryptSendsTheBlobAndDecodesThePlaintext() {
    let (client, requests) = mock(BASE_URI, |_, _| decrypted(b"hello"));
    let plaintext = kms(client).decrypt(&ciphertext("c2NhbGV3YXk="), b"");
    assert_eq!(b"hello", &*plaintext.unwrap());

    let request = requests.one();
    assert_eq!("POST", request.method);
    assert_eq!(format!("{BASE_URI}keys/{KEY_ID}/decrypt"), request.url);
    assert_eq!(fields(&[("ciphertext", "c2NhbGV3YXk=")]), request.json());
}

#[test]
fn testAadIsForwardedAsBase64AssociatedDataOnEncryptAndDecrypt() {
    let (client, requests) = mock(BASE_URI, |request, _| {
        if request.url.ends_with("/encrypt") {
            encrypted("c2NhbGV3YXk=")
        } else {
            decrypted(b"hello")
        }
    });
    let kms = kms(client);
    let ciphertext = kms.encrypt(KEY, b"hello", b"opaque-aad").unwrap();
    kms.decrypt(&ciphertext, b"opaque-aad").unwrap();
    let data: Vec<_> = requests
        .all()
        .iter()
        .map(|request| request.field("associated_data"))
        .collect();
    assert_eq!(vec![Some(base64::encode(b"opaque-aad")); 2], data);
}

#[test]
fn testHttp404OnEncryptSurfacesAsKeyNotFound() {
    let body = r#"{"type":"not_found","message":"resource is not found"}"#;
    let client = single(BASE_URI, response(404, body));
    assert_throws(KEY_NOT_FOUND, kms(client).encrypt(KEY, b"hello", b""));
}

#[rstest]
#[case::tampered_ciphertext(400)]
#[case::unknown_key(404)]
fn testDecryptMasksClientErrorsAsDecryptionFailures(#[case] status: i64) {
    let body = r#"{"type":"invalid_arguments","message":"invalid argument(s)"}"#;
    let client = single(BASE_URI, response(status, body));
    let result = kms(client).decrypt(&ciphertext("dGFtcGVyZWQ="), b"");
    assert_throws(DECRYPTION_FAILED, result);
}

#[rstest]
#[case::unauthorized(401, "authentication is denied")]
#[case::forbidden(403, "insufficient permissions")]
#[case::disabled_key(412, "precondition is not respected")]
#[case::rate_limited(429, "quota exceeded")]
#[case::server_error(500, "internal error")]
fn testDecryptDoesNotMaskAuthQuotaOrServerErrors(#[case] status: i64, #[case] message: &str) {
    let body = format!(r#"{{"type":"error","message":"{message}"}}"#);
    let client = single(BASE_URI, response(status, body));
    let result = kms(client).decrypt(&ciphertext("c2NhbGV3YXk="), b"");
    let expected = format!("Scaleway Key Manager request failed (HTTP {status}): \"{message}\".");
    assert_throws_message(RUNTIME, &expected, result);
}

#[test]
fn testHelpMessageIsAppendedToTheErrorMessage() {
    let body = r#"{"help_message":"asymmetric encryption does not support associated data","message":"precondition is not respected","precondition":"resource_not_usable","type":"precondition_failed"}"#;
    let client = single(BASE_URI, response(412, body));
    assert_throws_message(
        RUNTIME,
        "Scaleway Key Manager request failed (HTTP 412): \"precondition is not respected: asymmetric encryption does not support associated data\".",
        kms(client).encrypt(KEY, b"hello", b"opaque-aad"),
    );
}

#[test]
fn testNonJsonErrorBodyStillReportsTheStatus() {
    let client = single(BASE_URI, response(502, "<html>Bad Gateway</html>"));
    let result = kms(client).encrypt(KEY, b"hello", b"");
    assert_throws_message(RUNTIME, "HTTP 502", result);
}

#[test]
fn testTransportErrorIsWrapped() {
    let mut info = PhpArray::new();
    info.insert("error", Value::from("Connection refused"));
    let client = single(BASE_URI, MockResponse::new("", info));
    assert_throws_message(
        RUNTIME,
        "Failed to reach Scaleway Key Manager.",
        kms(client).encrypt(KEY, b"hello", b""),
    );
}

#[test]
fn testRedirectsAreNeverFollowedSoTheSecretKeyStaysOnTheApiHost() {
    let (client, requests) = mock(BASE_URI, |_, _| encrypted("c2NhbGV3YXk="));
    kms(client).encrypt(KEY, b"hello", b"").unwrap();
    let options = requests.one().options;
    assert_eq!(
        Some(&Value::Int(0)),
        options.get(&Key::from("max_redirects"))
    );
}

#[test]
fn testEncryptResponseWithoutCiphertextIsRejected() {
    let client = single(BASE_URI, ok(format!(r#"{{"key_id":"{KEY_ID}"}}"#)));
    let result = kms(client).encrypt(KEY, b"hello", b"");
    assert_throws_message(RUNTIME, "missing \"ciphertext\"", result);
}

#[test]
fn testDecryptResponseWithoutPlaintextIsRejected() {
    let client = single(BASE_URI, ok(format!(r#"{{"key_id":"{KEY_ID}"}}"#)));
    let result = kms(client).decrypt(&ciphertext("c2NhbGV3YXk="), b"");
    assert_throws_message(RUNTIME, "missing \"plaintext\"", result);
}

#[test]
fn testDecryptResponseWithNonBase64PlaintextIsRejected() {
    let body = format!(r#"{{"key_id":"{KEY_ID}","plaintext":"%%%"}}"#);
    let result = kms(single(BASE_URI, ok(body))).decrypt(&ciphertext("c2NhbGV3YXk="), b"");
    assert_throws_message(RUNTIME, "non-base64 plaintext", result);
}

#[rstest]
#[case::of_32_bytes(32, "")]
#[case::of_32_bytes_with_aad(32, "opaque-aad")]
#[case::of_16_bytes(16, "")]
#[case::of_64_bytes(64, "")]
#[case::of_64_bytes_with_aad(64, "opaque-aad")]
fn testGenerateDataKeyWrapsLocallyGeneratedBytesThroughEncrypt(
    #[case] length: i64,
    #[case] aad: &str,
) {
    let (client, requests) = mock(BASE_URI, |_, _| encrypted("d3JhcHBlZA=="));
    let data_key = kms(client).generate_data_key(KEY, length, aad.as_bytes());
    let data_key = data_key.unwrap();

    let request = requests.one();
    assert_eq!(format!("{BASE_URI}keys/{KEY_ID}/encrypt"), request.url);
    let expected = (!aad.is_empty()).then(|| base64::encode(aad.as_bytes()));
    assert_eq!(expected, request.field("associated_data"));
    let sent = base64::decode(request.field("plaintext").unwrap().as_bytes());
    assert_eq!(usize::try_from(length).unwrap(), sent.len());
    assert_eq!(sent, plaintext(&data_key));
    assert_eq!(ciphertext("d3JhcHBlZA=="), data_key.wrapped);
}

#[test]
fn testGenerateDataKeyRefusesKeysShorterThan16Bytes() {
    assert_throws_message(
        INVALID_ARGUMENT,
        "Data key length must be at least 16 bytes, 8 given.",
        kms(never(BASE_URI)).generate_data_key(KEY, 8, b""),
    );
}

#[test]
fn testWrapDataKeyEncryptsTheKeyWithItsAad() {
    let (client, requests) = mock(BASE_URI, |_, _| encrypted("d3JhcHBlZA=="));
    let wrapped = kms(client).wrap_data_key(KEY, &[0xcc; 32], b"opaque-aad");

    let request = requests.one();
    assert_eq!(format!("{BASE_URI}keys/{KEY_ID}/encrypt"), request.url);
    let expected = fields(&[
        ("plaintext", &base64::encode(&[0xcc; 32])),
        ("associated_data", &base64::encode(b"opaque-aad")),
    ]);
    assert_eq!(expected, request.json());
    assert_eq!(ciphertext("d3JhcHBlZA=="), wrapped.unwrap());
}

#[test]
fn testUnwrapDataKeyDecryptsTheWrappedKeyWithItsAad() {
    let (client, requests) = mock(BASE_URI, |_, _| decrypted(&[0xcc; 32]));
    let wrapped = ciphertext("d3JhcHBlZA==");
    let data_key = kms(client)
        .unwrap_data_key(&wrapped, b"opaque-aad")
        .unwrap();

    let request = requests.one();
    assert_eq!(format!("{BASE_URI}keys/{KEY_ID}/decrypt"), request.url);
    let aad = base64::encode(b"opaque-aad");
    let expected = format!(r#"{{"ciphertext":"d3JhcHBlZA==","associated_data":"{aad}"}}"#);
    assert_eq!(decoded(&expected), request.json());
    assert_eq!(wrapped, data_key.wrapped);
    assert_eq!(vec![0xcc; 32], plaintext(&data_key));
}
