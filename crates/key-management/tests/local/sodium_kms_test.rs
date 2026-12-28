//! `SodiumKms`.
//!
//! Upstream: symfony/key-management Tests/Local/SodiumKmsTest.php

use std::sync::Arc;

use php2rs_rustfony_key_management::exception::{
    DECRYPTION_FAILED, INVALID_ARGUMENT, KEY_NOT_FOUND, LOGIC,
};
use php2rs_rustfony_key_management::key_loader::InMemoryKeyLoader;
use php2rs_rustfony_key_management::local::SodiumKms;
use php2rs_rustfony_key_management::{
    Ciphertext, DataKeyGeneratorInterface as _, DecrypterInterface as _, EncrypterInterface as _,
};
use rstest::rstest;

use crate::support::{assert_throws, foreign, hex, plaintext, random, tampered};

fn kms_of(key_id: &str, key: impl Into<Vec<u8>>) -> SodiumKms {
    SodiumKms::new(Arc::new(InMemoryKeyLoader::new([(key_id, key)])))
}

fn kms() -> SodiumKms {
    SodiumKms::new(Arc::new(InMemoryKeyLoader::new([
        ("app", random(32)),
        ("app-rotated", random(32)),
    ])))
}

fn encrypted(kms: &SodiumKms) -> Vec<u8> {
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
    "018568c316378698b4ee6314639f7cbae4f5d56b7402129fbb74ea486da99b725b44cb1bab674bdc9bb5af03e8fe"
)]
#[case::aad(
    b"hello",
    b"tenant=acme",
    "01958c327ef07fa86ba0c8cd434ac93e29a2a9d6312665c20fcacfe94ade494165b1f7e7a778e73cd5d0ef2730fc"
)]
#[case::empty(
    b"",
    b"",
    "01d27fd4fc42f8666e34313a20e8fdad2120584440b1bfa87db484633604d888555f9782246929da0c"
)]
#[case::binary(
    b"\x00\xff",
    b"opaque\x00",
    "01082b347fcd793ab98e9085c0b413d1e354011d6defe34ccef58a93b9c0d6302ce4ed97f2b91a7c514294"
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
    "018568c316378698b4ee6314639f7cbae4f5d56b7402129fbb74ea486da99b725b44cb1bab674bdc9bb5af03e8fe"
)]
#[case::aad(
    b"tenant=acme",
    "01958c327ef07fa86ba0c8cd434ac93e29a2a9d6312665c20fcacfe94ade494165b1f7e7a778e73cd5d0ef2730fc"
)]
#[case::empty(
    b"",
    "01d27fd4fc42f8666e34313a20e8fdad2120584440b1bfa87db484633604d888555f9782246929da0c"
)]
#[case::binary(
    b"opaque\x00",
    "01082b347fcd793ab98e9085c0b413d1e354011d6defe34ccef58a93b9c0d6302ce4ed97f2b91a7c514294"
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
fn testDataKeyCannotBeUsedTwice() {
    let data_key = kms().generate_data_key(b"app", 32, b"").unwrap();
    plaintext(&data_key).unwrap();
    assert_throws(LOGIC, plaintext(&data_key));
}

#[test]
fn testDataKeyIsWipedOnExceptionInsideUse() {
    let data_key = kms().generate_data_key(b"app", 32, b"").unwrap();
    let result = data_key.use_key(|_| Err::<(), _>(foreign("RuntimeException", "boom")));
    assert_eq!("RuntimeException", result.unwrap_err().class);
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
