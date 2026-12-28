//! `InMemoryKms`.
//!
//! Upstream: symfony/key-management Tests/Test/InMemoryKmsTest.php

use php2rs_rustfony_key_management::exception::DECRYPTION_FAILED;
use php2rs_rustfony_key_management::test::InMemoryKms;
use php2rs_rustfony_key_management::{
    Ciphertext, DataKeyGeneratorInterface as _, DecrypterInterface as _, EncrypterInterface as _,
};

use crate::fixtures::in_memory;
use crate::support::{assert_throws, plaintext};

/// `bin2hex('tenant=acme')`.
const ACME: &str = "74656e616e743d61636d65";

#[test]
fn testRoundTrip() {
    let kms = in_memory();
    let ciphertext = kms.encrypt(b"app", b"hello", b"").unwrap();
    assert_eq!(b"hello", &kms.decrypt(&ciphertext, b"").unwrap()[..]);
}

#[test]
fn testCiphertextEmbedsTheInstanceTheKeyIdAndTheAadInPrefix() {
    let kms = InMemoryKms::named("vault");
    assert_eq!(
        b"encrypted/vault/app//hello",
        kms.encrypt(b"app", b"hello", b"").unwrap().blob.as_bytes()
    );
    assert_eq!(
        format!("encrypted/vault/app/{ACME}/hello").as_bytes(),
        kms.encrypt(b"app", b"hello", b"tenant=acme")
            .unwrap()
            .blob
            .as_bytes()
    );
}

#[test]
fn testAnotherInstanceCannotDecrypt() {
    let ciphertext = in_memory().encrypt(b"app", b"hello", b"").unwrap();
    assert_throws(DECRYPTION_FAILED, in_memory().decrypt(&ciphertext, b""));
}

#[test]
fn testTheNameIsRandomUnlessGiven() {
    assert_ne!(in_memory().name, in_memory().name);
    let vault = || InMemoryKms::named("vault");
    assert_eq!(b"vault", vault().name.as_bytes());
    let ciphertext = vault().encrypt(b"app", b"hello", b"").unwrap();
    assert_eq!(b"hello", &vault().decrypt(&ciphertext, b"").unwrap()[..]);
}

#[test]
fn testAadRoundTrip() {
    let kms = in_memory();
    let ciphertext = kms.encrypt(b"app", b"hello", b"tenant=acme").unwrap();
    assert_eq!(
        b"hello",
        &kms.decrypt(&ciphertext, b"tenant=acme").unwrap()[..]
    );
}

#[test]
fn testDecryptingWithMismatchedAadFails() {
    let kms = in_memory();
    let ciphertext = kms.encrypt(b"app", b"hello", b"tenant=acme").unwrap();
    assert_throws(
        DECRYPTION_FAILED,
        kms.decrypt(&ciphertext, b"tenant=globex"),
    );
}

#[test]
fn testDecryptingWithMissingAadFails() {
    let kms = in_memory();
    let ciphertext = kms.encrypt(b"app", b"hello", b"tenant=acme").unwrap();
    assert_throws(DECRYPTION_FAILED, kms.decrypt(&ciphertext, b""));
}

#[test]
fn testDecryptingPlaintextFails() {
    let ciphertext = Ciphertext::new("hello", "app");
    assert_throws(DECRYPTION_FAILED, in_memory().decrypt(&ciphertext, b""));
}

#[test]
fn testDecryptingUnderWrongKeyIdFails() {
    let kms = in_memory();
    let ciphertext = kms.encrypt(b"app", b"hello", b"").unwrap();
    let rerouted = Ciphertext::new(ciphertext.blob, "other-key");
    assert_throws(DECRYPTION_FAILED, kms.decrypt(&rerouted, b""));
}

#[test]
fn testKeyIdsContainingSlashesRoundTrip() {
    let kms = in_memory();
    let ciphertext = kms.encrypt(b"tenant-a/master", b"hello", b"").unwrap();
    assert_eq!(b"hello", &kms.decrypt(&ciphertext, b"").unwrap()[..]);
}

#[test]
fn testDataKeyRoundTripUsesEncryptUnderTheHood() {
    let kms = in_memory();
    let data_key = kms.generate_data_key(b"app", 32, b"").unwrap();
    let unwrapped = kms.unwrap_data_key(&data_key.wrapped, b"").unwrap();
    assert_eq!(
        plaintext(&data_key).unwrap(),
        plaintext(&unwrapped).unwrap()
    );
}

#[test]
fn testAWrappedDataKeyIsWhatEncryptWrites() {
    let kms = InMemoryKms::named("vault");
    let wrapped = kms
        .wrap_data_key(b"app", b"a data key", b"tenant=acme")
        .unwrap();
    assert_eq!(
        format!("encrypted/vault/app/{ACME}/a data key").as_bytes(),
        wrapped.blob.as_bytes()
    );
    let unwrapped = kms.unwrap_data_key(&wrapped, b"tenant=acme").unwrap();
    assert_eq!(b"a data key", &plaintext(&unwrapped).unwrap()[..]);
}
