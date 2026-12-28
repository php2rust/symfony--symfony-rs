//! `EnvelopeEncrypter`.
//!
//! Upstream: symfony/key-management Tests/EnvelopeEncrypterTest.php

use std::sync::{Arc, Mutex};

use php2rs_rustfony_key_management::envelope_format::EnvelopeFormat;
use php2rs_rustfony_key_management::exception::{DECRYPTION_FAILED, LOGIC, Result};
use php2rs_rustfony_key_management::key_loader::InMemoryKeyLoader;
use php2rs_rustfony_key_management::local::{OpenSslKms, SealedBoxKms};
use php2rs_rustfony_key_management::test::InMemoryKms;
use php2rs_rustfony_key_management::{
    Ciphertext, DataKey, DataKeyGeneratorInterface, EncrypterInterface as _, Envelope,
    EnvelopeDecrypterInterface as _, EnvelopeEncrypter, EnvelopeEncrypterInterface as _,
};
use rstest::rstest;

use crate::fixtures::{WrongLengthDataKeyKms, in_memory, open_ssl};
use crate::support::{assert_throws, assert_throws_message, plaintext, random, tampered};

fn encrypter() -> EnvelopeEncrypter {
    EnvelopeEncrypter::new(in_memory())
}

fn bytes(value: Option<&php2rs_compatibility_tools::value::PhpString>) -> &[u8] {
    value.unwrap().as_bytes()
}

/// `envelope` with other parts.
fn changed(
    envelope: &Envelope,
    key_id: &[u8],
    wrapped_dek: &[u8],
    tag: &[u8],
    ciphertext: &[u8],
) -> Envelope {
    Envelope::self_contained(key_id, wrapped_dek, envelope.iv.clone(), tag, ciphertext).unwrap()
}

#[rstest]
#[case::empty(Vec::new())]
#[case::small_text(b"hello".to_vec())]
#[case::unicode("héllo café 日本語".into())]
#[case::binary(b"\x00\xFF\x01\x02\x03\xFE".to_vec())]
#[case::long(b"lorem ipsum ".repeat(4096))]
fn testRoundTrip(#[case] payload: Vec<u8>) {
    let encrypter = encrypter();
    let envelope = encrypter.encrypt(b"app-key", &payload, b"").unwrap();
    assert_eq!(payload, encrypter.decrypt(&envelope, b"").unwrap());
}

#[test]
fn testRoundTripIsNotDeterministic() {
    let encrypter = encrypter();
    let encrypt = || {
        encrypter
            .encrypt(b"app-key", b"hello", b"")
            .unwrap()
            .to_bytes()
    };
    assert_ne!(encrypt(), encrypt());
}

#[test]
fn testEnvelopeRoundTripsThroughItsByteFraming() {
    let encrypter = encrypter();
    let original = encrypter.encrypt(b"app-key", b"hello", b"").unwrap();
    let reparsed = Envelope::from_bytes(original.to_bytes().as_bytes()).unwrap();
    assert_eq!(original, reparsed);
    assert_eq!(b"hello", &encrypter.decrypt(&reparsed, b"").unwrap()[..]);
}

#[test]
fn testTheEnvelopeIsWrittenInTheSelfContainedFormat() {
    let envelope = encrypter().encrypt(b"app-key", b"hello", b"").unwrap();
    assert_eq!(EnvelopeFormat::SELF_CONTAINED_ID, envelope.format.id());
    assert!(envelope.wrapped_dek.is_some());
    assert_eq!(None, envelope.reference);
}

const ARN: &str = "arn:aws:kms:eu-west-1:111122223333:key/1234abcd";

/// A backend that answers with the key that an alias names.
#[derive(Debug)]
struct ResolvingKms(Arc<InMemoryKms>);

impl DataKeyGeneratorInterface for ResolvingKms {
    fn generate_data_key(&self, key_id: &[u8], length: i64, aad: &[u8]) -> Result<DataKey> {
        let data_key = self.0.generate_data_key(key_id, length, aad)?;
        let wrapped = Ciphertext::new(data_key.wrapped.blob.clone(), ARN);
        Ok(DataKey::new(plaintext(&data_key)?, wrapped))
    }

    fn wrap_data_key(&self, key_id: &[u8], data_key: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        let blob = self.0.wrap_data_key(key_id, data_key, aad)?.blob;
        Ok(Ciphertext::new(blob, ARN))
    }

    fn unwrap_data_key(&self, wrapped: &Ciphertext, aad: &[u8]) -> Result<DataKey> {
        let wrapped = Ciphertext::new(wrapped.blob.clone(), "alias/app-key");
        self.0.unwrap_data_key(&wrapped, aad)
    }
}

#[test]
fn testTheEnvelopeRecordsTheKeyIdReportedByTheBackend() {
    let resolving = Arc::new(ResolvingKms(in_memory()));
    let envelope = EnvelopeEncrypter::new(resolving.clone())
        .encrypt(b"alias/app-key", b"hello", b"")
        .unwrap();
    assert_eq!(ARN.as_bytes(), bytes(envelope.key_id.as_ref()));
    let decrypted = EnvelopeEncrypter::new(resolving).decrypt(&envelope, b"");
    assert_eq!(b"hello", &decrypted.unwrap()[..]);
}

#[test]
fn testAadRoundTrip() {
    let encrypter = encrypter();
    let envelope = encrypter
        .encrypt(b"app-key", b"hello", b"tenant=acme")
        .unwrap();
    let decrypted = encrypter.decrypt(&envelope, b"tenant=acme").unwrap();
    assert_eq!(b"hello", &decrypted[..]);
}

#[test]
fn testWrongAadFails() {
    let encrypter = encrypter();
    let envelope = encrypter
        .encrypt(b"app-key", b"hello", b"tenant=acme")
        .unwrap();
    assert_throws(
        DECRYPTION_FAILED,
        encrypter.decrypt(&envelope, b"tenant=globex"),
    );
}

/// Records the associated data that a backend gets.
#[derive(Debug)]
struct SpyingKms {
    inner: Arc<InMemoryKms>,
    seen: Mutex<Vec<Vec<u8>>>,
}

impl SpyingKms {
    fn see(&self, aad: &[u8]) -> &InMemoryKms {
        self.seen.lock().unwrap().push(aad.to_vec());
        &self.inner
    }
}

impl DataKeyGeneratorInterface for SpyingKms {
    fn generate_data_key(&self, key_id: &[u8], length: i64, aad: &[u8]) -> Result<DataKey> {
        self.see(aad).generate_data_key(key_id, length, aad)
    }

    fn wrap_data_key(&self, key_id: &[u8], data_key: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.see(aad).wrap_data_key(key_id, data_key, aad)
    }

    fn unwrap_data_key(&self, wrapped: &Ciphertext, aad: &[u8]) -> Result<DataKey> {
        self.see(aad).unwrap_data_key(wrapped, aad)
    }
}

#[test]
fn testTheAadDoesNotReachTheKms() {
    let spying = Arc::new(SpyingKms {
        inner: in_memory(),
        seen: Mutex::default(),
    });
    let encrypter = EnvelopeEncrypter::new(spying.clone());
    let envelope = encrypter
        .encrypt(b"app-key", b"hello", b"tenant=acme")
        .unwrap();
    let decrypted = encrypter.decrypt(&envelope, b"tenant=acme").unwrap();
    assert_eq!(b"hello", &decrypted[..]);
    assert_eq!(vec![Vec::<u8>::new(); 2], *spying.seen.lock().unwrap());
}

#[test]
fn testAnAadIsBoundOnABackendThatRefusesAuthenticatedData() {
    let keys = InMemoryKeyLoader::new([("app-key", crate::local::keypair())]);
    let encrypter = EnvelopeEncrypter::new(Arc::new(SealedBoxKms::new(Arc::new(keys))));
    let envelope = encrypter
        .encrypt(b"app-key", b"hello", b"tenant=acme")
        .unwrap();
    let decrypted = encrypter.decrypt(&envelope, b"tenant=acme").unwrap();
    assert_eq!(b"hello", &decrypted[..]);
    assert_throws(
        DECRYPTION_FAILED,
        encrypter.decrypt(&envelope, b"tenant=globex"),
    );
}

#[test]
fn testEnvelopeIsPortableAcrossEncrypterInstances() {
    let kms = in_memory();
    let envelope = EnvelopeEncrypter::new(kms.clone())
        .encrypt(b"app-key", b"hello", b"")
        .unwrap();
    let decrypted = EnvelopeEncrypter::new(kms).decrypt(&envelope, b"").unwrap();
    assert_eq!(b"hello", &decrypted[..]);
}

/// `envelope` decrypts, `other` does not.
#[track_caller]
fn assert_only_the_original(encrypter: &EnvelopeEncrypter, envelope: &Envelope, other: &Envelope) {
    let decrypted = encrypter.decrypt(envelope, b"context").unwrap();
    assert_eq!(b"hello", &decrypted[..]);
    assert_throws(DECRYPTION_FAILED, encrypter.decrypt(other, b"context"));
}

#[test]
fn testChangingTheKeyIdToAnAliasIsRejected() {
    let key = random(32);
    let keys = InMemoryKeyLoader::new([("app", key.clone()), ("alias", key)]);
    let encrypter = EnvelopeEncrypter::new(Arc::new(OpenSslKms::new(Arc::new(keys))));
    let envelope = encrypter.encrypt(b"app", b"hello", b"context").unwrap();
    let aliased = changed(
        &envelope,
        b"alias",
        bytes(envelope.wrapped_dek.as_ref()),
        envelope.tag.as_bytes(),
        envelope.ciphertext.as_bytes(),
    );
    assert_only_the_original(&encrypter, &envelope, &aliased);
}

#[test]
fn testChangingTheWrappingOfTheSameDataKeyIsRejected() {
    let kms = open_ssl("app");
    let encrypter = EnvelopeEncrypter::new(kms.clone());
    let envelope = encrypter.encrypt(b"app", b"hello", b"context").unwrap();
    let wrapped_dek = bytes(envelope.wrapped_dek.as_ref());
    let wrapped = kms
        .unwrap_data_key(&Ciphertext::new(wrapped_dek, "app"), b"")
        .unwrap()
        .use_key(|key| kms.encrypt(b"app", key, b""))
        .unwrap();
    let rewrapped = changed(
        &envelope,
        wrapped.key_id.as_bytes(),
        wrapped.blob.as_bytes(),
        envelope.tag.as_bytes(),
        envelope.ciphertext.as_bytes(),
    );
    assert_ne!(wrapped_dek, wrapped.blob.as_bytes());
    assert_only_the_original(&encrypter, &envelope, &rewrapped);
}

/// A backend that knows one data key only.
#[derive(Debug)]
struct OneKeyKms;

impl DataKeyGeneratorInterface for OneKeyKms {
    fn generate_data_key(&self, _key_id: &[u8], _length: i64, _aad: &[u8]) -> Result<DataKey> {
        Ok(DataKey::new([b'K'; 32], Ciphertext::new("bc", "a")))
    }

    fn wrap_data_key(&self, _key_id: &[u8], _data_key: &[u8], _aad: &[u8]) -> Result<Ciphertext> {
        Ok(Ciphertext::new("", ""))
    }

    fn unwrap_data_key(&self, wrapped: &Ciphertext, _aad: &[u8]) -> Result<DataKey> {
        Ok(DataKey::new([b'K'; 32], wrapped.clone()))
    }
}

#[test]
fn testTheKeyIdAndWrappingCannotBeShiftedIntoEachOther() {
    let encrypter = EnvelopeEncrypter::new(Arc::new(OneKeyKms));
    let envelope = encrypter.encrypt(b"a", b"hello", b"context").unwrap();
    let shifted = changed(
        &envelope,
        b"ab",
        b"c",
        envelope.tag.as_bytes(),
        envelope.ciphertext.as_bytes(),
    );
    assert_only_the_original(&encrypter, &envelope, &shifted);
}

#[test]
fn testTamperedCiphertextFails() {
    let encrypter = encrypter();
    let mut envelope = encrypter.encrypt(b"app-key", b"hello world", b"").unwrap();
    envelope.ciphertext = tampered(envelope.ciphertext.as_bytes()).into();
    assert_throws(DECRYPTION_FAILED, encrypter.decrypt(&envelope, b""));
}

#[test]
fn testTamperedTagFails() {
    let encrypter = encrypter();
    let mut envelope = encrypter.encrypt(b"app-key", b"hello", b"").unwrap();
    let mut tag = envelope.tag.as_bytes().to_vec();
    tag[0] ^= 1;
    envelope.tag = tag.into();
    assert_throws(DECRYPTION_FAILED, encrypter.decrypt(&envelope, b""));
}

#[test]
fn testEnvelopeKmsIsCalledForGenerateAndUnwrap() {
    let kms = in_memory();
    let encrypter = EnvelopeEncrypter::new(kms.clone());
    let before = kms.calls();
    let envelope = encrypter.encrypt(b"app-key", b"hello", b"").unwrap();
    assert_eq!(before + 2, kms.calls());
    encrypter.decrypt(&envelope, b"").unwrap();
    assert_eq!(before + 3, kms.calls());
}

const WRONG_LENGTH: &str = "The data key must be 32 bytes long for \"aes-256-gcm\", 16 given.";

#[test]
fn testADataKeyOfTheWrongLengthIsRefusedAtEncryptTime() {
    let encrypter = EnvelopeEncrypter::new(Arc::new(WrongLengthDataKeyKms {
        length: 16,
        kms: in_memory(),
    }));
    assert_throws_message(
        LOGIC,
        WRONG_LENGTH,
        encrypter.encrypt(b"app-key", b"hello", b""),
    );
}

#[test]
fn testADataKeyOfTheWrongLengthIsRefusedAtDecryptTime() {
    let kms = in_memory();
    let envelope = EnvelopeEncrypter::new(kms.clone())
        .encrypt(b"app-key", b"hello", b"")
        .unwrap();
    let decrypter = EnvelopeEncrypter::new(Arc::new(WrongLengthDataKeyKms { length: 16, kms }));
    assert_throws_message(LOGIC, WRONG_LENGTH, decrypter.decrypt(&envelope, b""));
}
