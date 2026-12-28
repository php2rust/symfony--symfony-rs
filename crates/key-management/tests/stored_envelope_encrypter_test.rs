//! `StoredEnvelopeEncrypter`.
//!
//! Upstream: symfony/key-management Tests/StoredEnvelopeEncrypterTest.php

use std::sync::Arc;

use php2rs_rustfony_key_management::envelope_format::EnvelopeFormat;
use php2rs_rustfony_key_management::exception::{DATA_KEY_NOT_FOUND, DECRYPTION_FAILED, LOGIC};
use php2rs_rustfony_key_management::test::{InMemoryDataKeyStore, InMemoryDataKeyStoreOptions};
use php2rs_rustfony_key_management::{
    DataKey, DataKeyStoreInterface, EncrypterInterface as _, Envelope,
    EnvelopeDecrypterInterface as _, EnvelopeEncrypter, EnvelopeEncrypterInterface as _,
    RewrappableDataKeyStoreInterface as _, StoredEnvelopeEncrypter,
};

use crate::fixtures::{FixedKeyStore, default_store, first_row, in_memory, store};
use crate::support::{assert_throws, assert_throws_message, tampered};

const EMAIL: &[u8] = b"user.email";

fn setup() -> (Arc<InMemoryDataKeyStore>, StoredEnvelopeEncrypter) {
    let store = Arc::new(default_store());
    let encrypter = StoredEnvelopeEncrypter::new(store.clone(), None);
    (store, encrypter)
}

fn encrypt(encrypter: &StoredEnvelopeEncrypter, payload: &[u8]) -> Envelope {
    encrypter.encrypt(EMAIL, payload, b"").unwrap()
}

#[track_caller]
fn assert_decrypts(payload: &str, encrypter: &StoredEnvelopeEncrypter, envelope: &Envelope) {
    let decrypted = encrypter.decrypt(envelope, b"").unwrap();
    assert_eq!(payload.as_bytes(), &decrypted[..]);
}

/// `envelope` with another reference.
fn pointed_at(reference: &[u8], envelope: &Envelope) -> Envelope {
    Envelope::referencing(
        reference,
        envelope.iv.clone(),
        envelope.tag.clone(),
        envelope.ciphertext.clone(),
        envelope.salt.clone(),
    )
    .unwrap()
}

#[test]
fn testRoundTrip() {
    let (_, encrypter) = setup();
    let envelope = encrypt(&encrypter, b"jane@example.com");
    assert_decrypts("jane@example.com", &encrypter, &envelope);
}

#[test]
fn testTheEnvelopeIsWrittenInTheStoredFormat() {
    let (store, encrypter) = setup();
    let envelope = encrypt(&encrypter, b"hello");
    assert_eq!(EnvelopeFormat::Stored, envelope.format);
    assert_eq!(None, envelope.wrapped_dek);
    assert_eq!(
        Some(&store.current(EMAIL).unwrap().reference),
        envelope.reference.as_ref()
    );
}

#[test]
fn testAllPayloadsOfAScopeShareOneDataKey() {
    let (store, encrypter) = setup();
    let first = encrypt(&encrypter, b"one");
    let second = encrypt(&encrypter, b"two");
    assert_eq!(first.reference, second.reference);
    assert_eq!(1, store.all(None).unwrap().len());
}

#[test]
fn testTwoScopesDoNotShareTheirDataKey() {
    let (_, encrypter) = setup();
    let email = encrypt(&encrypter, b"hello");
    let phone = encrypter.encrypt(b"user.phone", b"hello", b"").unwrap();
    assert_ne!(email.reference, phone.reference);
}

#[test]
fn testAPayloadWrittenBeforeARotationStillDecrypts() {
    let (store, encrypter) = setup();
    let envelope = encrypt(&encrypter, b"written before");
    store.rotate(EMAIL).unwrap();
    assert_decrypts("written before", &encrypter, &envelope);
    assert_ne!(envelope.reference, encrypt(&encrypter, b"after").reference);
}

fn fixed(reference: &'static str) -> StoredEnvelopeEncrypter {
    let key = vec![b'K'; 32];
    StoredEnvelopeEncrypter::new(Arc::new(FixedKeyStore { reference, key }), None)
}

#[test]
fn testAChangedReferenceToTheSameDataKeyIsRejected() {
    let encrypter = fixed("first");
    let envelope = encrypter.encrypt(EMAIL, b"hello", b"context").unwrap();
    let decrypted = encrypter.decrypt(&envelope, b"context").unwrap();
    assert_eq!(b"hello", &decrypted[..]);
    let aliased = pointed_at(b"second", &envelope);
    assert_throws(DECRYPTION_FAILED, encrypter.decrypt(&aliased, b"context"));
}

#[test]
fn testTheReferenceAndAadCannotBeShiftedIntoEachOther() {
    let encrypter = fixed("a");
    let envelope = encrypter.encrypt(EMAIL, b"hello", b"bc").unwrap();
    let decrypted = encrypter.decrypt(&envelope, b"bc").unwrap();
    assert_eq!(b"hello", &decrypted[..]);
    let shifted = pointed_at(b"ab", &envelope);
    assert_throws(DECRYPTION_FAILED, encrypter.decrypt(&shifted, b"c"));
}

#[test]
fn testAnEnvelopeSurvivesRewrappingItsStoredDataKey() {
    let new = in_memory();
    let store = Arc::new(store([("old", in_memory()), ("new", new.clone())], "old"));
    let encrypter = StoredEnvelopeEncrypter::new(store.clone(), None);
    let envelope = encrypter.encrypt(EMAIL, b"hello", b"context").unwrap();
    let bytes = envelope.to_bytes();

    let handle = store
        .get(envelope.reference.as_ref().unwrap().as_bytes())
        .unwrap();
    let rewrapped = handle
        .use_key(|key| Ok(DataKey::new(key, new.encrypt(b"new-master", key, b"")?)))
        .unwrap();
    store
        .rewrap(&first_row(&store), &rewrapped, b"new", false)
        .unwrap();
    store.forget();

    let reparsed = Envelope::from_bytes(bytes.as_bytes()).unwrap();
    let decrypted = encrypter.decrypt(&reparsed, b"context").unwrap();
    assert_eq!(b"hello", &decrypted[..]);
    assert_eq!(bytes, envelope.to_bytes());
}

#[test]
fn testAnEnvelopeSurvivesItsOwnFraming() {
    let (_, encrypter) = setup();
    let bytes = encrypt(&encrypter, b"through the wire").to_bytes();
    let envelope = Envelope::from_bytes(bytes.as_bytes()).unwrap();
    assert_decrypts("through the wire", &encrypter, &envelope);
}

#[test]
fn testTheAadMustMatch() {
    let (_, encrypter) = setup();
    let envelope = encrypter.encrypt(EMAIL, b"hello", b"tenant=acme").unwrap();
    assert_throws(
        DECRYPTION_FAILED,
        encrypter.decrypt(&envelope, b"tenant=globex"),
    );
}

#[test]
fn testTheSameDataKeyServesTwoDifferentAads() {
    let (_, encrypter) = setup();
    let aads = [&b"tenant=acme"[..], b"tenant=globex"];
    let envelopes = aads.map(|aad| encrypter.encrypt(EMAIL, b"hello", aad).unwrap());
    assert_eq!(envelopes[0].reference, envelopes[1].reference);
    for (envelope, aad) in envelopes.iter().zip(aads) {
        assert_eq!(b"hello", &encrypter.decrypt(envelope, aad).unwrap()[..]);
    }
}

#[test]
fn testALostDataKeyIsReportedAsSuch() {
    let (_, encrypter) = setup();
    let orphan = pointed_at(&[0; 16], &encrypt(&encrypter, b"hello"));
    assert_throws(DATA_KEY_NOT_FOUND, encrypter.decrypt(&orphan, b""));
}

#[test]
fn testATamperedCiphertextFails() {
    let (_, encrypter) = setup();
    let mut envelope = encrypt(&encrypter, b"hello world");
    envelope.ciphertext = tampered(envelope.ciphertext.as_bytes()).into();
    assert_throws(DECRYPTION_FAILED, encrypter.decrypt(&envelope, b""));
}

#[test]
fn testASelfContainedEnvelopeIsRefusedWithoutAFallback() {
    let (_, encrypter) = setup();
    let legacy = EnvelopeEncrypter::new(in_memory())
        .encrypt(b"app", b"hello", b"")
        .unwrap();
    assert_throws_message(
        LOGIC,
        "which is what the \"key_management.store.read_self_contained\" option does.",
        encrypter.decrypt(&legacy, b""),
    );
}

#[test]
fn testTheMigrationReadsBothFormatsAndWritesTheStoredOne() {
    let legacy = Arc::new(EnvelopeEncrypter::new(in_memory()));
    let migrating = StoredEnvelopeEncrypter::new(Arc::new(default_store()), Some(legacy.clone()));
    let before = legacy
        .encrypt(b"app", b"written before the store", b"")
        .unwrap();
    let after = encrypt(&migrating, b"written after the store");
    assert_decrypts("written before the store", &migrating, &before);
    assert_decrypts("written after the store", &migrating, &after);
    assert_eq!(EnvelopeFormat::Stored, after.format);
}

const WRONG_LENGTH: &str = "The data key must be 32 bytes long for \"aes-256-gcm\", 16 given.";

fn store_of_short_keys() -> Arc<InMemoryDataKeyStore> {
    let store = InMemoryDataKeyStore::new(InMemoryDataKeyStoreOptions {
        key_bytes: 16,
        ..InMemoryDataKeyStoreOptions::default()
    });
    Arc::new(store.unwrap())
}

#[test]
fn testAStoreHandingOutDataKeysOfTheWrongLengthIsRefusedAtEncryptTime() {
    let encrypter = StoredEnvelopeEncrypter::new(store_of_short_keys(), None);
    assert_throws_message(LOGIC, WRONG_LENGTH, encrypter.encrypt(EMAIL, b"hello", b""));
}

#[test]
fn testAStoredDataKeyOfTheWrongLengthIsRefusedAtDecryptTime() {
    let store = store_of_short_keys();
    let (_, encrypter) = setup();
    let reference = store.current(EMAIL).unwrap().reference.clone();
    let foreign = pointed_at(reference.as_bytes(), &encrypt(&encrypter, b"hello"));
    assert_throws_message(
        LOGIC,
        WRONG_LENGTH,
        StoredEnvelopeEncrypter::new(store, None).decrypt(&foreign, b""),
    );
}

/// The master key and the wrapped data key of a row, and the parts of a
/// stored payload.
fn converted(store: &InMemoryDataKeyStore, envelope: &Envelope) -> Envelope {
    let wrapped = first_row(store).wrapped;
    Envelope::self_contained(
        wrapped.key_id,
        wrapped.blob,
        envelope.iv.clone(),
        envelope.tag.clone(),
        envelope.ciphertext.clone(),
    )
    .unwrap()
}

#[test]
fn testAPayloadConvertedToTheOtherFormatIsRefusedWithoutAFallback() {
    let (store, encrypter) = setup();
    let envelope = encrypt(&encrypter, b"jane@example.com");
    assert_throws_message(
        LOGIC,
        "The envelope carries its own data key",
        encrypter.decrypt(&converted(&store, &envelope), b""),
    );
}

#[test]
fn testAFallbackDoesNotReadAPayloadConvertedToTheOtherFormat() {
    let kms = in_memory();
    let store = Arc::new(store([("default", kms.clone())], "default"));
    let fallback = Arc::new(EnvelopeEncrypter::new(kms));
    let encrypter = StoredEnvelopeEncrypter::new(store.clone(), Some(fallback));
    let envelope = encrypt(&encrypter, b"jane@example.com");
    assert_decrypts("jane@example.com", &encrypter, &envelope);
    let converted = converted(&store, &envelope);
    assert_throws(DECRYPTION_FAILED, encrypter.decrypt(&converted, b""));
}

#[test]
fn testAnEnvelopeRePointedAtAnotherScopesKeyDoesNotDecrypt() {
    let (store, encrypter) = setup();
    let envelope = encrypt(&encrypter, b"hello");
    let reference = store.current(b"user.phone").unwrap().reference.clone();
    let swapped = pointed_at(reference.as_bytes(), &envelope);
    assert_throws(DECRYPTION_FAILED, encrypter.decrypt(&swapped, b""));
}
