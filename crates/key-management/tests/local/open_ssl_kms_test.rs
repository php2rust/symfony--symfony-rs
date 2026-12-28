//! `OpenSslKms`.
//!
//! Upstream: symfony/key-management Tests/Local/OpenSslKmsTest.php

use std::sync::Arc;

use php2rs_rustfony_key_management::exception::{
    DECRYPTION_FAILED, INVALID_ARGUMENT, KEY_NOT_FOUND,
};
use php2rs_rustfony_key_management::key_loader::InMemoryKeyLoader;
use php2rs_rustfony_key_management::local::OpenSslKms;
use php2rs_rustfony_key_management::{
    Ciphertext, DataKeyGeneratorInterface as _, DecrypterInterface as _, EncrypterInterface as _,
};
use rstest::rstest;

use crate::support::{assert_throws, hex, plaintext, random, tampered};

fn kms_of(key_id: &str, key: impl Into<Vec<u8>>) -> OpenSslKms {
    OpenSslKms::new(Arc::new(InMemoryKeyLoader::new([(key_id, key)])))
}

fn kms() -> OpenSslKms {
    OpenSslKms::new(Arc::new(InMemoryKeyLoader::new([
        ("app", random(32)),
        ("app-rotated", random(32)),
    ])))
}

fn encrypted(kms: &OpenSslKms) -> Vec<u8> {
    let ciphertext = kms.encrypt(b"app", b"hello", b"").unwrap();
    ciphertext.blob.as_bytes().to_vec()
}

#[test]
fn testRoundTrip() {
    let kms = kms();
    let ciphertext = kms.encrypt(b"app", b"hello", b"").unwrap();
    assert_eq!(b"app", ciphertext.key_id.as_bytes());
    assert_ne!(b"hello", ciphertext.blob.as_bytes());
    assert_eq!(b"hello", &kms.decrypt(&ciphertext, b"").unwrap()[..]);
}

#[test]
fn testDecryptFromReconstructedCiphertext() {
    let kms = kms();
    let ciphertext = Ciphertext::new(encrypted(&kms), "app");
    assert_eq!(b"hello", &kms.decrypt(&ciphertext, b"").unwrap()[..]);
}

#[test]
fn testCiphertextsAreNotDeterministic() {
    let kms = kms();
    assert_ne!(encrypted(&kms), encrypted(&kms));
}

#[rstest]
#[case::plain(
    b"hello",
    b"",
    "013db53c318d437d074bb8d7ae1296e7753517b22de1f3ffd370559c0dd7cd353152"
)]
#[case::aad(
    b"hello",
    b"tenant=acme",
    "012c8a4c867d43aefe06ca3a9d56218d66ff0dd5b23e36350655c78baec2aee589ed"
)]
#[case::empty(b"", b"", "01a39aab0505f01a295ecde7d73385f257a840d7af67ad8e6f0300a537")]
#[case::binary(
    b"\x00\xff",
    b"opaque\x00",
    "01f9708e81f934d57cc793fea5abd5abf3a2205ddb696fbff1f7f811306138"
)]
fn testDecryptLegacyDeterministicCiphertext(
    #[case] plaintext: &[u8],
    #[case] aad: &[u8],
    #[case] blob: &str,
) {
    let kms = kms_of("app", vec![1; 32]);
    let ciphertext = Ciphertext::new(hex(blob), "app");
    assert_eq!(plaintext, &kms.decrypt(&ciphertext, aad).unwrap()[..]);
}

#[rstest]
#[case::plain(
    b"",
    "013db53c318d437d074bb8d7ae1296e7753517b22de1f3ffd370559c0dd7cd353152"
)]
#[case::aad(
    b"tenant=acme",
    "012c8a4c867d43aefe06ca3a9d56218d66ff0dd5b23e36350655c78baec2aee589ed"
)]
#[case::empty(b"", "01a39aab0505f01a295ecde7d73385f257a840d7af67ad8e6f0300a537")]
#[case::binary(
    b"opaque\x00",
    "01f9708e81f934d57cc793fea5abd5abf3a2205ddb696fbff1f7f811306138"
)]
fn testCannotDecryptLegacyDeterministicCiphertextWithWrongAad(
    #[case] aad: &[u8],
    #[case] blob: &str,
) {
    let kms = kms_of("app", vec![1; 32]);
    let ciphertext = Ciphertext::new(hex(blob), "app");
    let aad = [aad, b"-changed"].concat();
    assert_throws(DECRYPTION_FAILED, kms.decrypt(&ciphertext, &aad));
}

#[test]
fn testDecryptionFailsOnTamperedCiphertext() {
    let kms = kms();
    let ciphertext = Ciphertext::new(tampered(&encrypted(&kms)), "app");
    assert_throws(DECRYPTION_FAILED, kms.decrypt(&ciphertext, b""));
}

#[test]
fn testDecryptionFailsOnWrongKey() {
    let kms = kms();
    let ciphertext = Ciphertext::new(encrypted(&kms), "app-rotated");
    assert_throws(DECRYPTION_FAILED, kms.decrypt(&ciphertext, b""));
}

#[test]
fn testDecryptionFailsOnUnknownVersion() {
    let kms = kms();
    let mut blob = encrypted(&kms);
    blob[0] = 0xff;
    let ciphertext = Ciphertext::new(blob, "app");
    assert_throws(DECRYPTION_FAILED, kms.decrypt(&ciphertext, b""));
}

#[test]
fn testDecryptionFailsOnTruncatedBlob() {
    let ciphertext = Ciphertext::new("\x01", "app");
    assert_throws(DECRYPTION_FAILED, kms().decrypt(&ciphertext, b""));
}

#[test]
fn testAadIsEnforced() {
    let kms = kms();
    let ciphertext = kms.encrypt(b"app", b"hello", b"tenant=acme").unwrap();
    assert_eq!(
        b"hello",
        &kms.decrypt(&ciphertext, b"tenant=acme").unwrap()[..]
    );
    assert_throws(
        DECRYPTION_FAILED,
        kms.decrypt(&ciphertext, b"tenant=globex"),
    );
}

#[test]
fn testAadIsForwardedAsOpaqueBytes() {
    let kms = kms();
    let aad = b"\x00\xFFopaque-bytes";
    let ciphertext = kms.encrypt(b"app", b"hello", aad).unwrap();
    assert_eq!(b"hello", &kms.decrypt(&ciphertext, aad).unwrap()[..]);
}

#[test]
fn testEncryptOnUnknownKeyThrows() {
    assert_throws(KEY_NOT_FOUND, kms().encrypt(b"missing", b"hello", b""));
}

#[test]
fn testDecryptOnUnknownKeyMasksAsDecryptionFailure() {
    let ciphertext = Ciphertext::new("whatever", "missing");
    assert_throws(DECRYPTION_FAILED, kms().decrypt(&ciphertext, b""));
}

#[test]
fn testInvalidKeyMaterialIsRejectedOnFirstUse() {
    let kms = kms_of("short", "too-short");
    assert_throws(INVALID_ARGUMENT, kms.encrypt(b"short", b"hello", b""));
}

#[test]
fn testGenerateDataKeyExposesPlaintextOnceAndWrapsItUnderTheMasterKey() {
    let kms = kms();
    let data_key = kms.generate_data_key(b"app", 32, b"").unwrap();
    let captured = plaintext(&data_key).unwrap();
    assert_eq!(32, captured.len());
    assert_eq!(captured, kms.decrypt(&data_key.wrapped, b"").unwrap());
    assert!(data_key.is_consumed());
}

#[test]
fn testGenerateDataKeyRejectsTooShortLength() {
    assert_throws(INVALID_ARGUMENT, kms().generate_data_key(b"app", 8, b""));
}

#[test]
fn testUnwrapDataKeyRoundTripsTheDek() {
    let kms = kms();
    let original = kms.generate_data_key(b"app", 32, b"").unwrap();
    let captured = plaintext(&original).unwrap();
    let recovered = kms.unwrap_data_key(&original.wrapped, b"").unwrap();
    assert_eq!(captured, plaintext(&recovered).unwrap());
}

#[test]
fn testAWrappedDataKeyIsUnwrappedUnderTheSameAad() {
    let kms = kms();
    let key = [0xaa; 32];
    let wrapped = kms.wrap_data_key(b"app", &key, b"tenant=acme").unwrap();
    let unwrapped = kms.unwrap_data_key(&wrapped, b"tenant=acme").unwrap();
    assert_eq!(key, plaintext(&unwrapped).unwrap()[..]);
    assert_throws(
        DECRYPTION_FAILED,
        kms.unwrap_data_key(&wrapped, b"tenant=globex"),
    );
}

#[test]
fn testUnwrapDataKeyOnTamperedCiphertextFails() {
    let kms = kms();
    let wrapped = kms.generate_data_key(b"app", 32, b"").unwrap().wrapped;
    let ciphertext = Ciphertext::new(tampered(wrapped.blob.as_bytes()), "app");
    assert_throws(DECRYPTION_FAILED, kms.unwrap_data_key(&ciphertext, b""));
}
