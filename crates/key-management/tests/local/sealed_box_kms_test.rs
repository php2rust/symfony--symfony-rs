//! `SealedBoxKms`.
//!
//! Upstream: symfony/key-management Tests/Local/SealedBoxKmsTest.php

use std::sync::Arc;

use php2rs_rustfony_key_management::exception::{
    DECRYPTION_FAILED, INVALID_ARGUMENT, KEY_NOT_FOUND, UNSUPPORTED_OPERATION,
};
use php2rs_rustfony_key_management::key_loader::InMemoryKeyLoader;
use php2rs_rustfony_key_management::local::SealedBoxKms;
use php2rs_rustfony_key_management::{
    Ciphertext, DataKeyGeneratorInterface as _, DecrypterInterface as _, EncrypterInterface as _,
};
use rstest::rstest;

use super::{keypair, public_key};
use crate::support::{assert_throws, assert_throws_message, hex, plaintext, tampered};

fn kms_of(key: &[u8]) -> SealedBoxKms {
    SealedBoxKms::new(Arc::new(InMemoryKeyLoader::new([("app", key)])))
}

fn without_keys() -> SealedBoxKms {
    SealedBoxKms::new(Arc::new(InMemoryKeyLoader::new::<&str, Vec<u8>>([])))
}

fn encrypt(kms: &SealedBoxKms) -> Ciphertext {
    kms.encrypt(b"app", b"hello", b"").unwrap()
}

#[test]
fn testRoundTripWithKeypair() {
    let kms = kms_of(&keypair());
    let ciphertext = encrypt(&kms);
    assert_ne!(b"hello", ciphertext.blob.as_bytes());
    assert_eq!(b"hello", &kms.decrypt(&ciphertext, b"").unwrap()[..]);
}

#[test]
fn testEncryptOnlyDeploymentCanEncryptWithPublicKeyOnly() {
    let keypair = keypair();
    let ciphertext = encrypt(&kms_of(public_key(&keypair)));
    let reader = kms_of(&keypair);
    assert_eq!(b"hello", &reader.decrypt(&ciphertext, b"").unwrap()[..]);
}

#[test]
fn testDecryptingWithPublicKeyOnlyFailsWithoutLeakingTheReason() {
    let keypair = keypair();
    let ciphertext = encrypt(&kms_of(&keypair));
    let writer = kms_of(public_key(&keypair));
    assert_throws(DECRYPTION_FAILED, writer.decrypt(&ciphertext, b""));
}

#[test]
fn testCiphertextsAreNotDeterministic() {
    let kms = kms_of(&keypair());
    assert_ne!(encrypt(&kms).blob, encrypt(&kms).blob);
}

#[test]
fn testTamperedCiphertextFails() {
    let kms = kms_of(&keypair());
    let ciphertext = Ciphertext::new(tampered(encrypt(&kms).blob.as_bytes()), "app");
    assert_throws(DECRYPTION_FAILED, kms.decrypt(&ciphertext, b""));
}

#[test]
fn testInvalidKeyMaterialIsRejectedAtFirstUse() {
    let kms = kms_of(b"too-short");
    assert_throws(INVALID_ARGUMENT, kms.encrypt(b"app", b"hello", b""));
}

#[rstest]
#[case::zero("0000000000000000000000000000000000000000000000000000000000000000")]
#[case::one("0100000000000000000000000000000000000000000000000000000000000000")]
#[case::order_8("e0eb7a7c3b41b8ae1656e3faf19fc46ada098deb9c32b1fd866205165f49b800")]
#[case::p_minus_1("ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f")]
fn testASmallOrderPublicKeyIsRejected(#[case] public_key: &str) {
    assert_throws_message(
        INVALID_ARGUMENT,
        "Key \"app\" is not a valid X25519 public key.",
        kms_of(&hex(public_key)).encrypt(b"app", b"hello", b""),
    );
}

#[test]
fn testEncryptOnUnknownKeyThrows() {
    assert_throws(
        KEY_NOT_FOUND,
        without_keys().encrypt(b"missing", b"hello", b""),
    );
}

#[test]
fn testDecryptOnUnknownKeyMasksAsDecryptionFailure() {
    let ciphertext = Ciphertext::new("whatever", "missing");
    assert_throws(DECRYPTION_FAILED, without_keys().decrypt(&ciphertext, b""));
}

#[test]
fn testNonEmptyAadIsRejectedOnEncrypt() {
    let kms = kms_of(&keypair());
    assert_throws(
        UNSUPPORTED_OPERATION,
        kms.encrypt(b"app", b"hello", b"tenant=acme"),
    );
}

#[test]
fn testNonEmptyAadIsRejectedOnDecrypt() {
    let kms = kms_of(&keypair());
    let ciphertext = Ciphertext::new("whatever", "app");
    assert_throws(
        UNSUPPORTED_OPERATION,
        kms.decrypt(&ciphertext, b"tenant=acme"),
    );
}

#[test]
fn testDataKeyRoundTrip() {
    let kms = kms_of(&keypair());
    let data_key = kms.generate_data_key(b"app", 32, b"").unwrap();
    let captured = plaintext(&data_key).unwrap();
    assert_eq!(32, captured.len());
    let unwrapped = kms.unwrap_data_key(&data_key.wrapped, b"").unwrap();
    assert_eq!(captured, plaintext(&unwrapped).unwrap());
}

#[test]
fn testADataKeyWrappedWithThePublicKeyOnlyIsUnwrappedWithTheKeypair() {
    let keypair = keypair();
    let wrapped = kms_of(public_key(&keypair))
        .wrap_data_key(b"app", &[0xaa; 32], b"")
        .unwrap();
    let unwrapped = kms_of(&keypair).unwrap_data_key(&wrapped, b"").unwrap();
    assert_eq!([0xaa; 32], plaintext(&unwrapped).unwrap()[..]);
}

#[test]
fn testDataKeyGenerationOnEncryptOnlyDeploymentWorks() {
    let writer = kms_of(public_key(&keypair()));
    let data_key = writer.generate_data_key(b"app", 32, b"").unwrap();
    assert_eq!(32, plaintext(&data_key).unwrap().len());
}
