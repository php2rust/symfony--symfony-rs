//! Port of Symfony\Component\KeyManagement\Bridge\Scaleway\Tests\ScalewayKmsIntegrationTest.php.
//!
//! These tests use a real key of Scaleway Key Manager with the usage
//! `symmetric_encryption`. Set `SCALEWAY_KMS_TEST_SECRET_KEY`,
//! `SCALEWAY_KMS_TEST_REGION` and `SCALEWAY_KMS_TEST_KEY_ID` to run them;
//! `SCALEWAY_KMS_TEST_ASYMMETRIC_KEY_ID` is the id of a key with the usage
//! `asymmetric_encryption`. Without them, a test says that it is skipped.
//!
//! Upstream: symfony/scaleway-key-management Tests/ScalewayKmsIntegrationTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::base64;
use php2rs_compatibility_tools::value::url::rawurlencode;
use php2rs_rustfony_scaleway_key_management::{ScalewayKms, ScalewayKmsFactory};
use symfony_key_management::crypto::random_bytes;
use symfony_key_management::exception::{DECRYPTION_FAILED, KEY_NOT_FOUND, RUNTIME};
use symfony_key_management::{
    Ciphertext, DataKeyGeneratorInterface as _, DecrypterInterface as _, Dsn,
    EncrypterInterface as _, Envelope, EnvelopeDecrypterInterface as _, EnvelopeEncrypter,
    EnvelopeEncrypterInterface as _,
};

use crate::support::{assert_throws, plaintext};

const UNKNOWN_KEY_ID: &[u8] = b"00000000-0000-4000-8000-000000000000";

struct Service {
    kms: Arc<ScalewayKms>,
    secret_key: String,
    region: String,
    key_id: Vec<u8>,
}

fn create_kms(secret_key: &str, region: &str) -> Arc<ScalewayKms> {
    let dsn = [
        b"scaleway-kms://",
        &*rawurlencode(secret_key.as_bytes()),
        b"@default?region=",
        region.as_bytes(),
    ]
    .concat();
    let dsn = Dsn::from_string(&dsn).unwrap();
    Arc::new(ScalewayKmsFactory::default().create_kms(&dsn).unwrap())
}

fn variable(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

/// `setUp()`: `None` skips the test.
fn service() -> Option<Service> {
    let names = [
        "SCALEWAY_KMS_TEST_SECRET_KEY",
        "SCALEWAY_KMS_TEST_REGION",
        "SCALEWAY_KMS_TEST_KEY_ID",
    ];
    let [Some(secret_key), Some(region), Some(key_id)] = names.map(variable) else {
        eprintln!("skipped: {} must be set.", names.join(", "));
        return None;
    };
    Some(Service {
        kms: create_kms(&secret_key, &region),
        secret_key,
        region,
        key_id: key_id.into_bytes(),
    })
}

/// The key of the asymmetric tests.
fn asymmetric_key() -> Option<Vec<u8>> {
    let key_id = variable("SCALEWAY_KMS_TEST_ASYMMETRIC_KEY_ID");
    if key_id.is_none() {
        eprintln!("skipped: SCALEWAY_KMS_TEST_ASYMMETRIC_KEY_ID must be set.");
    }
    key_id.map(String::into_bytes)
}

#[test]
fn testEncryptDecryptRoundTrip() {
    let Some(Service { kms, key_id, .. }) = service() else {
        return;
    };
    let message = [b"binary \x00\xFF payload ", &*random_bytes(32).unwrap()].concat();
    let ciphertext = kms.encrypt(&key_id, &message, b"").unwrap();
    assert_eq!(key_id, ciphertext.key_id.as_bytes());
    let blob = ciphertext.blob.as_bytes();
    assert!(!blob.windows(message.len()).any(|part| part == message));
    assert_eq!(message, kms.decrypt(&ciphertext, b"").unwrap());
}

#[test]
fn testCiphertextSurvivesASerializationRoundTrip() {
    let Some(Service { kms, key_id, .. }) = service() else {
        return;
    };
    let ciphertext = kms.encrypt(&key_id, b"hello", b"").unwrap();
    let read = Ciphertext::new(ciphertext.as_php_string().clone(), &*key_id);
    assert_eq!(b"hello", &*kms.decrypt(&read, b"").unwrap());
}

#[test]
fn testAadIsEnforced() {
    let Some(Service { kms, key_id, .. }) = service() else {
        return;
    };
    let ciphertext = kms.encrypt(&key_id, b"hello", b"tenant=42").unwrap();
    assert_eq!(b"hello", &*kms.decrypt(&ciphertext, b"tenant=42").unwrap());
    assert_throws(DECRYPTION_FAILED, kms.decrypt(&ciphertext, b"tenant=43"));
}

#[test]
fn testMissingAadOnDecryptFails() {
    let Some(Service { kms, key_id, .. }) = service() else {
        return;
    };
    let ciphertext = kms.encrypt(&key_id, b"hello", b"tenant=42").unwrap();
    assert_throws(DECRYPTION_FAILED, kms.decrypt(&ciphertext, b""));
}

#[test]
fn testTamperedCiphertextFails() {
    let Some(Service { kms, key_id, .. }) = service() else {
        return;
    };
    let ciphertext = kms.encrypt(&key_id, b"hello", b"").unwrap();
    let mut bytes = base64::decode_strict(ciphertext.blob.as_bytes()).unwrap();
    *bytes.last_mut().unwrap() ^= 1;
    let tampered = Ciphertext::new(base64::encode(&bytes), &*key_id);
    assert_throws(DECRYPTION_FAILED, kms.decrypt(&tampered, b""));
}

#[test]
fn testGeneratedDataKeyUnwrapsToTheSameBytes() {
    let Some(Service { kms, key_id, .. }) = service() else {
        return;
    };
    let data_key = kms.generate_data_key(&key_id, 32, b"").unwrap();
    let key = plaintext(&data_key);
    assert_eq!(32, key.len());
    let unwrapped = kms.unwrap_data_key(&data_key.wrapped, b"").unwrap();
    assert_eq!(key, plaintext(&unwrapped));
}

#[test]
fn testGeneratedDataKeyWithAadIsBoundToIt() {
    let Some(Service { kms, key_id, .. }) = service() else {
        return;
    };
    let data_key = kms.generate_data_key(&key_id, 32, b"column=email").unwrap();
    let unwrapped = kms.unwrap_data_key(&data_key.wrapped, b"column=email");
    assert_eq!(plaintext(&data_key), plaintext(&unwrapped.unwrap()));
    let result = kms.unwrap_data_key(&data_key.wrapped, b"column=phone");
    assert_throws(DECRYPTION_FAILED, result);
}

#[test]
fn testEnvelopeEncryptionRoundTripThroughTheFactory() {
    let Some(Service { kms, key_id, .. }) = service() else {
        return;
    };
    let envelopes = EnvelopeEncrypter::new(kms);
    let payload = random_bytes(200_000).unwrap();
    let envelope = envelopes
        .encrypt(&key_id, &payload, b"file=report.pdf")
        .unwrap();
    let read = Envelope::from_bytes(envelope.to_bytes().as_ref()).unwrap();
    let decrypted = envelopes.decrypt(&read, b"file=report.pdf").unwrap();
    assert_eq!(payload, decrypted);
}

#[test]
fn testUnknownKeyOnEncryptIsReportedAsKeyNotFound() {
    let Some(Service { kms, .. }) = service() else {
        return;
    };
    let result = kms.encrypt(UNKNOWN_KEY_ID, b"hello", b"");
    assert_throws(KEY_NOT_FOUND, result);
}

#[test]
fn testUnknownKeyOnDecryptIsMaskedAsDecryptionFailure() {
    let Some(Service { kms, key_id, .. }) = service() else {
        return;
    };
    let ciphertext = kms.encrypt(&key_id, b"hello", b"").unwrap();
    let ciphertext = Ciphertext::new(ciphertext.blob, UNKNOWN_KEY_ID);
    assert_throws(DECRYPTION_FAILED, kms.decrypt(&ciphertext, b""));
}

#[test]
fn testCiphertextFromAnotherRegionFailsToDecrypt() {
    let Some(service) = service() else {
        return;
    };
    let ciphertext = service.kms.encrypt(&service.key_id, b"hello", b"").unwrap();
    let region = if service.region == "fr-par" {
        "nl-ams"
    } else {
        "fr-par"
    };
    let kms = create_kms(&service.secret_key, region);
    assert_throws(DECRYPTION_FAILED, kms.decrypt(&ciphertext, b""));
}

#[test]
fn testAsymmetricKeyRefusesAadInsteadOfIgnoringIt() {
    let (Some(Service { kms, .. }), Some(key_id)) = (service(), asymmetric_key()) else {
        return;
    };
    let ciphertext = kms.encrypt(&key_id, b"hello", b"").unwrap();
    assert_eq!(b"hello", &*kms.decrypt(&ciphertext, b"").unwrap());

    let e = assert_throws(RUNTIME, kms.encrypt(&key_id, b"hello", b"tenant=42"));
    let message = e.message.to_string_lossy();
    let rest = message.split_once("HTTP 412").unwrap().1;
    assert!(rest.contains("asymmetric encryption does not support associated data"));
}

#[test]
fn testAsymmetricKeyGeneratesDataKeysOfAnyLength() {
    let (Some(Service { kms, .. }), Some(key_id)) = (service(), asymmetric_key()) else {
        return;
    };
    for length in [16_u8, 32, 64] {
        let data_key = kms.generate_data_key(&key_id, length.into(), b"").unwrap();
        let key = plaintext(&data_key);
        assert_eq!(usize::from(length), key.len());
        let unwrapped = kms.unwrap_data_key(&data_key.wrapped, b"").unwrap();
        assert_eq!(key, plaintext(&unwrapped));
    }
}

#[test]
fn testInvalidSecretKeyIsNotMaskedOnDecrypt() {
    let Some(service) = service() else {
        return;
    };
    let ciphertext = service.kms.encrypt(&service.key_id, b"hello", b"").unwrap();
    let kms = create_kms("00000000-0000-4000-8000-000000000000", &service.region);
    let e = assert_throws(RUNTIME, kms.decrypt(&ciphertext, b""));
    let message = e.message.to_string_lossy();
    assert!(message.contains("HTTP 401") || message.contains("HTTP 403"));
}
