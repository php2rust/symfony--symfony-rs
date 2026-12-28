//! `EnvelopeEncrypter` with `SodiumKms`, each with its real cryptography.
//!
//! Upstream: symfony/key-management Tests/Local/SodiumEnvelopeEncrypterTest.php

use std::sync::Arc;

use php2rs_rustfony_key_management::exception::DECRYPTION_FAILED;
use php2rs_rustfony_key_management::key_loader::InMemoryKeyLoader;
use php2rs_rustfony_key_management::local::SodiumKms;
use php2rs_rustfony_key_management::{
    Envelope, EnvelopeDecrypterInterface as _, EnvelopeEncrypter, EnvelopeEncrypterInterface as _,
};
use rstest::rstest;

use crate::support::{assert_throws, random};

fn kms() -> Arc<SodiumKms> {
    Arc::new(SodiumKms::new(Arc::new(InMemoryKeyLoader::new([(
        "app-key",
        random(32),
    )]))))
}

fn encrypter() -> EnvelopeEncrypter {
    EnvelopeEncrypter::new(kms())
}

#[rstest]
#[case::empty(Vec::new())]
#[case::short_text(b"hello world".to_vec())]
#[case::unicode("héllo café 日本語 🔐".into())]
#[case::binary(b"\x00\xFF\x01\x02\x03\xFE\nplus\nlines".to_vec())]
#[case::large(random(256 * 1024))]
fn testRealCryptoRoundTrip(#[case] payload: Vec<u8>) {
    let encrypter = encrypter();
    let envelope = encrypter.encrypt(b"app-key", &payload, b"").unwrap();
    assert_eq!(payload, encrypter.decrypt(&envelope, b"").unwrap());
}

#[test]
fn testEnvelopeRoundTripsThroughByteFraming() {
    let encrypter = encrypter();
    let bytes = encrypter
        .encrypt(b"app-key", b"hello world", b"")
        .unwrap()
        .to_bytes();
    let reparsed = Envelope::from_bytes(bytes.as_bytes()).unwrap();
    assert_eq!(Some("app-key".into()), reparsed.key_id);
    assert_eq!(
        b"hello world",
        &encrypter.decrypt(&reparsed, b"").unwrap()[..]
    );
}

#[test]
fn testAadIsBoundToBothLayers() {
    let encrypter = encrypter();
    let envelope = encrypter
        .encrypt(b"app-key", b"hello", b"tenant=acme")
        .unwrap();
    assert_eq!(
        b"hello",
        &encrypter.decrypt(&envelope, b"tenant=acme").unwrap()[..]
    );
    assert_throws(
        DECRYPTION_FAILED,
        encrypter.decrypt(&envelope, b"tenant=globex"),
    );
}

#[test]
fn testEnvelopePortabilityAcrossEncrypterInstances() {
    let kms = kms();
    let envelope = EnvelopeEncrypter::new(kms.clone())
        .encrypt(b"app-key", b"hello", b"")
        .unwrap();
    let other = EnvelopeEncrypter::new(kms);
    assert_eq!(b"hello", &other.decrypt(&envelope, b"").unwrap()[..]);
}

#[test]
fn testDecryptingUnderADifferentKeyFailsCleanly() {
    let envelope = encrypter().encrypt(b"app-key", b"hello", b"").unwrap();
    assert_throws(DECRYPTION_FAILED, encrypter().decrypt(&envelope, b""));
}
