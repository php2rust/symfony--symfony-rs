//! Port of Symfony\Component\KeyManagement\Bridge\GoogleCloudKms\Tests\GoogleCloudKmsIntegrityTest.php.
//!
//! Upstream: symfony/google-cloud-key-management Tests/GoogleCloudKmsIntegrityTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::base64;
use php2rs_rustfony_google_cloud_key_management::GoogleCloudKms;
use rstest::rstest;
use symfony_http_client::{MockHttpClient, MockResponse};
use symfony_key_management::exception::{DECRYPTION_FAILED, RUNTIME, is_a};
use symfony_key_management::{
    Ciphertext, DataKeyGeneratorInterface as _, DecrypterInterface as _, EncrypterInterface as _,
};

use crate::google_cloud_kms_test::{BASE, KEY};
use crate::support::{
    Requests, StaticToken, assert_throws_message, mock, ok, plaintext, response, single,
};

/// "123456789", and its checksum.
const CIPHERTEXT: &str = "MTIzNDU2Nzg5";
const CHECKSUM: &str = "3808858755";
const FAILED: &str = "integrity verification failed";

fn kms(client: Arc<MockHttpClient>) -> GoogleCloudKms {
    GoogleCloudKms::new(client, Arc::new(StaticToken("token")))
}

/// `encryptedResponse([$field => $value])`, with JSON values. A field that
/// is `null` counts as absent.
fn encrypted(replaced: Option<(&str, &str)>) -> Arc<MockResponse> {
    let name = format!("\"{KEY}/cryptoKeyVersions/1\"");
    let ciphertext = format!("\"{CIPHERTEXT}\"");
    let checksum = format!("\"{CHECKSUM}\"");
    let fields = [
        ("name", &*name),
        ("ciphertext", &ciphertext),
        ("ciphertextCrc32c", &checksum),
        ("verifiedPlaintextCrc32c", "true"),
        ("verifiedAdditionalAuthenticatedDataCrc32c", "true"),
    ];
    let fields = fields.map(|(field, value)| {
        let value = match replaced {
            Some((name, replacement)) if name == field => replacement,
            _ => value,
        };
        format!("\"{field}\":{value}")
    });
    ok(format!("{{{}}}", fields.join(",")))
}

/// `['plaintext' => CIPHERTEXT, 'plaintextCrc32c' => $checksum]`.
fn decrypted(checksum: &str) -> Arc<MockResponse> {
    ok(format!(
        r#"{{"plaintext":"{CIPHERTEXT}","plaintextCrc32c":"{checksum}"}}"#
    ))
}

fn ciphertext() -> Ciphertext {
    Ciphertext::new(CIPHERTEXT, KEY)
}

#[track_caller]
fn assert_same_requests(requests: &Requests, count: usize) {
    let requests = requests.all();
    assert_eq!(count, requests.len());
    assert!(
        requests
            .iter()
            .all(|request| request.body == requests[0].body)
    );
}

#[rstest]
#[case::empty(b"", "0")]
#[case::castagnoli_test_vector(b"123456789", CHECKSUM)]
#[case::binary(b"\0\xFF\x80", "1097972865")]
fn testEncryptSendsChecksumsOfTheUnencodedBytes(#[case] plaintext: &[u8], #[case] checksum: &str) {
    let without_aad = plaintext.is_empty();
    let (client, requests) = mock(BASE, move |_, _| {
        let replaced = ("verifiedAdditionalAuthenticatedDataCrc32c", "false");
        encrypted(without_aad.then_some(replaced))
    });
    let result = kms(client).encrypt(KEY.as_bytes(), plaintext, plaintext);
    let request = requests.one();
    assert_eq!(Some(checksum), request.field("plaintextCrc32c").as_deref());
    let aad = request.field("additionalAuthenticatedDataCrc32c");
    assert_eq!((!without_aad).then_some(checksum), aad.as_deref());
    assert_eq!(ciphertext(), result.unwrap());
}

#[test]
fn testDecryptSendsChecksumsOfTheUnencodedBytes() {
    let (client, requests) = mock(BASE, |_, _| decrypted(CHECKSUM));
    let plaintext = kms(client).decrypt(&ciphertext(), b"123456789").unwrap();
    assert_eq!(b"123456789", &*plaintext);
    let request = requests.one();
    for field in ["ciphertextCrc32c", "additionalAuthenticatedDataCrc32c"] {
        assert_eq!(Some(CHECKSUM), request.field(field).as_deref());
    }
}

/// `provideInvalidEncryptIntegrityFields()`.
const INVALID_FIELDS: [(&str, &str); 8] = [
    ("ciphertextCrc32c", "null"),
    ("ciphertextCrc32c", "\"0\""),
    ("ciphertextCrc32c", "[]"),
    ("verifiedPlaintextCrc32c", "null"),
    ("verifiedPlaintextCrc32c", "false"),
    ("verifiedPlaintextCrc32c", "\"true\""),
    ("verifiedAdditionalAuthenticatedDataCrc32c", "null"),
    ("verifiedAdditionalAuthenticatedDataCrc32c", "false"),
];

#[test]
fn testEncryptRejectsPersistentIntegrityFailures() {
    for field in INVALID_FIELDS {
        let (client, requests) = mock(BASE, move |_, _| encrypted(Some(field)));
        let result = kms(client).encrypt(KEY.as_bytes(), b"hello", b"context");
        assert_throws_message(RUNTIME, FAILED, result);
        assert_eq!(3, requests.count(), "{field:?}");
    }
}

#[test]
fn testEncryptRetriesTransientIntegrityFailures() {
    for field in INVALID_FIELDS {
        let (client, requests) = mock(BASE, move |_, count| {
            encrypted((count == 1).then_some(field))
        });
        let result = kms(client).encrypt(KEY.as_bytes(), b"hello", b"context");
        assert_eq!(ciphertext(), result.unwrap());
        assert_same_requests(&requests, 2);
    }
}

#[rstest]
#[case::missing("", "null")]
#[case::nonstring("", "[]")]
#[case::unversioned("", "\"KEY\"")]
#[case::other_key("", "\"KEY-other/cryptoKeyVersions/1\"")]
#[case::nonnumeric_version("", "\"KEY/cryptoKeyVersions/one\"")]
#[case::nested_version("", "\"KEY/cryptoKeyVersions/1/cryptoKeyVersions/2\"")]
#[case::wrong_pinned_version("/cryptoKeyVersions/1", "\"KEY/cryptoKeyVersions/2\"")]
fn testEncryptRejectsUnexpectedKeyVersions(#[case] version: &str, #[case] name: &str) {
    let answer = encrypted(Some(("name", &name.replace("KEY", KEY))));
    let key_id = format!("{KEY}{version}");
    let result = kms(single(BASE, answer)).encrypt(key_id.as_bytes(), b"hello", b"");
    assert_throws_message(RUNTIME, "key version", result);
}

#[rstest]
#[case::missing("null")]
#[case::mismatched("\"1\"")]
#[case::malformed("\"not-a-checksum\"")]
#[case::negative("-1")]
#[case::out_of_range("\"4294967296\"")]
#[case::array("[]")]
#[case::boolean("false")]
fn testDecryptRejectsAnOmittedPlaintextWithAnInvalidChecksum(#[case] checksum: &'static str) {
    let (client, requests) = mock(BASE, move |_, _| {
        ok(format!(r#"{{"plaintextCrc32c":{checksum}}}"#))
    });
    let result = kms(client).decrypt(&ciphertext(), b"");
    assert_throws_message(RUNTIME, FAILED, result);
    assert_eq!(3, requests.count());
}

#[test]
fn testDecryptRejectsPersistentPlaintextChecksumMismatches() {
    let (client, requests) = mock(BASE, |_, _| decrypted("0"));
    let result = kms(client).decrypt(&ciphertext(), b"");
    assert_throws_message(RUNTIME, FAILED, result);
    assert_eq!(3, requests.count());
}

/// The first checksum is wrong, the next ones are right.
fn transient(count: usize) -> &'static str {
    if count == 1 { "0" } else { CHECKSUM }
}

#[test]
fn testDecryptRetriesTransientPlaintextChecksumMismatches() {
    let (client, requests) = mock(BASE, |_, count| decrypted(transient(count)));
    let plaintext = kms(client).decrypt(&ciphertext(), b"context").unwrap();
    assert_eq!(b"123456789", &*plaintext);
    assert_same_requests(&requests, 2);
}

#[rstest]
#[case::omitted_empty_plaintext(r#"{"plaintextCrc32c":"0"}"#, b"")]
#[case::numeric_zero_checksum(r#"{"plaintextCrc32c":0}"#, b"")]
#[case::explicit_empty_plaintext(r#"{"plaintext":"","plaintextCrc32c":"0"}"#, b"")]
#[case::unsigned_checksum(
    r#"{"plaintext":"MTIzNDU2Nzg5","plaintextCrc32c":"3808858755"}"#,
    b"123456789"
)]
#[case::numeric_checksum(r#"{"plaintext":"AP+A","plaintextCrc32c":1097972865}"#, b"\0\xFF\x80")]
fn testDecryptAcceptsValidChecksums(#[case] body: &'static str, #[case] expected: &[u8]) {
    let result = kms(single(BASE, ok(body))).decrypt(&ciphertext(), b"");
    assert_eq!(expected, result.unwrap());
}

#[rstest]
#[case("generate")]
#[case("wrap")]
#[case("unwrap")]
fn testDataKeyOperationsRetryIntegrityFailuresWithTheSameKey(#[case] operation: &'static str) {
    let (client, requests) = mock(BASE, move |_, count| {
        if operation == "unwrap" {
            return decrypted(transient(count));
        }
        encrypted((count == 1).then_some(("ciphertextCrc32c", "\"0\"")))
    });
    let kms = kms(client);
    let key = KEY.as_bytes();
    match operation {
        "generate" => {
            let data_key = kms.generate_data_key(key, 32, b"").unwrap();
            assert_eq!(
                Some(base64::encode(&plaintext(&data_key))),
                requests.all()[0].field("plaintext")
            );
        }
        "wrap" => {
            let wrapped = kms.wrap_data_key(key, b"123456789", b"").unwrap();
            assert_eq!(ciphertext(), wrapped);
        }
        _ => {
            let data_key = kms.unwrap_data_key(&ciphertext(), b"").unwrap();
            assert_eq!(b"123456789", &*plaintext(&data_key));
        }
    }
    assert_same_requests(&requests, 2);
}

#[rstest]
#[case::encrypt_plaintext(false, "plaintext_crc32c", false)]
#[case::encrypt_aad(false, "additional_authenticated_data_crc32c", false)]
#[case::decrypt_ciphertext(true, "ciphertext_crc32c", false)]
#[case::decrypt_aad(true, "additional_authenticated_data_crc32c", false)]
#[case::persistent_encryption_failure(false, "plaintext_crc32c", true)]
#[case::persistent_decryption_failure(true, "ciphertext_crc32c", true)]
fn testChecksumErrorsFromTheServerAreRetriedWithoutExposingTheirDetails(
    #[case] decrypt: bool,
    #[case] field: &'static str,
    #[case] persistent: bool,
) {
    let (client, requests) = mock(BASE, move |_, count| {
        if persistent || count == 1 {
            return response(
                400,
                format!(
                    r#"{{"error":{{"status":"INVALID_ARGUMENT","message":"The checksum in field {field} did not match the data in the request: SENSITIVE-CHECKSUM."}}}}"#
                ),
            );
        }
        if decrypt {
            decrypted(CHECKSUM)
        } else {
            encrypted(None)
        }
    });
    let kms = kms(client);
    let result = if decrypt {
        kms.decrypt(&ciphertext(), b"context")
    } else {
        let result = kms.encrypt(KEY.as_bytes(), b"hello", b"context");
        result.map(|ciphertext| ciphertext.blob.as_bytes().to_vec())
    };
    if persistent {
        let e = assert_throws_message(RUNTIME, FAILED, result);
        assert!(!is_a(&e, DECRYPTION_FAILED));
        assert!(!format!("{e:?}").contains("SENSITIVE-CHECKSUM"));
        assert_eq!(None, e.previous);
    } else {
        let expected = if decrypt { "123456789" } else { CIPHERTEXT };
        assert_eq!(expected.as_bytes(), result.unwrap());
    }
    assert_same_requests(&requests, if persistent { 3 } else { 2 });
}
