//! `InMemoryDataKeyStore`.
//!
//! Upstream: symfony/key-management Tests/Test/InMemoryDataKeyStoreTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpString;
use php2rs_rustfony_key_management::exception::{
    DATA_KEY_NOT_FOUND, DECRYPTION_FAILED, LOGIC, RUNTIME,
};
use php2rs_rustfony_key_management::local::OpenSslKms;
use php2rs_rustfony_key_management::test::{InMemoryDataKeyStore, InMemoryDataKeyStoreOptions};
use php2rs_rustfony_key_management::{
    DataKey, DataKeyStoreInterface as _, EncrypterInterface as _,
    RewrappableDataKeyStoreInterface as _, StoredDataKey,
};
use symfony_clock::MockClock;
use symfony_uid::uuid::{Static, Uuid, UuidClass};

use crate::fixtures::{
    DerivedKeyKms, default_store, first_row, in_memory, open_ssl, store, store_options,
};
use crate::support::{assert_throws, assert_throws_message, key_of, random};

const EMAIL: &[u8] = b"user.email";

fn reference(store: &InMemoryDataKeyStore, scope: &[u8]) -> PhpString {
    store.current(scope).unwrap().reference.clone()
}

fn plaintext_of(store: &InMemoryDataKeyStore) -> Vec<u8> {
    key_of(&store.current(EMAIL).unwrap()).unwrap()
}

fn count(store: &InMemoryDataKeyStore) -> usize {
    store.all(None).unwrap().len()
}

fn with_options(options: InMemoryDataKeyStoreOptions) -> InMemoryDataKeyStore {
    InMemoryDataKeyStore::new(options).unwrap()
}

fn with_secrets(secrets: &[&str]) -> InMemoryDataKeyStore {
    with_options(InMemoryDataKeyStoreOptions {
        secrets: Some(secrets.iter().map(|secret| (*secret).into()).collect()),
        ..InMemoryDataKeyStoreOptions::default()
    })
}

#[test]
fn testTheFirstCallCreatesTheKeyOfTheScope() {
    let store = default_store();
    assert!(!store.current(EMAIL).unwrap().is_released());
    assert_eq!(1, count(&store));
}

#[test]
fn testTheSameScopeKeepsTheSameKey() {
    let store = default_store();
    assert_eq!(reference(&store, EMAIL), reference(&store, EMAIL));
    assert_eq!(1, count(&store));
}

#[test]
fn testTwoScopesGetTwoKeys() {
    let store = default_store();
    assert_ne!(reference(&store, EMAIL), reference(&store, b"user.phone"));
    assert_eq!(2, count(&store));
}

#[test]
fn testTheReferenceIsATimeOrderedUuidOf16Bytes() {
    let reference = reference(&default_store(), EMAIL);
    assert_eq!(16, reference.len());
    let uuid = Uuid::from_binary(Static::Class(UuidClass::Uuid), reference.as_bytes()).unwrap();
    assert_eq!(UuidClass::V7, uuid.class());
}

#[test]
fn testGetResolvesTheKeyThatWasStored() {
    let store = default_store();
    let handle = store.current(EMAIL).unwrap();
    let plaintext = key_of(&handle).unwrap();
    store.forget();
    let stored = store.get(handle.reference.as_bytes()).unwrap();
    assert_eq!(plaintext, key_of(&stored).unwrap());
}

#[test]
fn testGetOnAnUnknownReferenceThrows() {
    assert_throws_message(
        DATA_KEY_NOT_FOUND,
        "Data key \"6e6f7065\" was not found in the store.",
        default_store().get(b"nope"),
    );
}

#[test]
fn testRotationRetiresTheCurrentKeyWithoutLosingIt() {
    let store = default_store();
    let retired = store.current(EMAIL).unwrap();
    let plaintext = key_of(&retired).unwrap();
    let fresh = store.rotate(EMAIL).unwrap();
    assert_ne!(retired.reference, fresh.reference);
    assert_eq!(fresh.reference, reference(&store, EMAIL));
    let stored = store.get(retired.reference.as_bytes()).unwrap();
    assert_eq!(plaintext, key_of(&stored).unwrap());
}

fn with_max_age(seconds: i64) -> InMemoryDataKeyStore {
    with_options(InMemoryDataKeyStoreOptions {
        max_age_seconds: Some(seconds),
        ..InMemoryDataKeyStoreOptions::default()
    })
}

#[test]
fn testAZeroMaxAgeRotatesOnEveryCall() {
    let store = with_max_age(0);
    assert_ne!(reference(&store, EMAIL), reference(&store, EMAIL));
}

#[test]
fn testAnUnreachedMaxAgeDoesNotRotate() {
    let store = with_max_age(3600);
    assert_eq!(reference(&store, EMAIL), reference(&store, EMAIL));
}

#[test]
fn testTheClockDatesTheReferenceAndTellsWhenItRetires() {
    let clock = Arc::new(MockClock::new("2020-01-01 00:00:00", None).unwrap());
    let store = with_options(InMemoryDataKeyStoreOptions {
        max_age_seconds: Some(3600),
        clock: Some(clock.clone()),
        ..InMemoryDataKeyStoreOptions::default()
    });
    let first = reference(&store, EMAIL);
    let uuid = Uuid::from_binary(Static::Class(UuidClass::Uuid), first.as_bytes()).unwrap();
    assert_eq!(
        clock.now().get_timestamp(),
        uuid.get_date_time().unwrap().unwrap().get_timestamp()
    );
    clock.sleep(3599).unwrap();
    assert_eq!(first, reference(&store, EMAIL));
    clock.sleep(1).unwrap();
    assert_ne!(first, reference(&store, EMAIL));
}

#[test]
fn testAllListsInCreationOrder() {
    let store = default_store();
    let created = [reference(&store, b"a"), reference(&store, b"b")];
    let listed: Vec<PhpString> = store
        .all(None)
        .unwrap()
        .into_iter()
        .map(|row| row.reference)
        .collect();
    assert_eq!(created[..], listed);
}

#[test]
fn testAllFiltersByClient() {
    let store = store([], "aws");
    store.current(EMAIL).unwrap();
    assert_eq!(1, store.all(Some(b"aws")).unwrap().len());
    assert_eq!(0, store.all(Some(b"azure")).unwrap().len());
}

#[test]
fn testRewrapKeepsTheReferenceAndTheScope() {
    let store = store(
        [("default", in_memory()), ("azure", in_memory())],
        "default",
    );
    let plaintext = plaintext_of(&store);
    let row = first_row(&store);
    let rewrapped = DataKey::new(plaintext, row.wrapped.clone());
    store.rewrap(&row, &rewrapped, b"azure", false).unwrap();
    let rewrapped = first_row(&store);
    assert_eq!(row.reference, rewrapped.reference);
    assert_eq!(EMAIL, rewrapped.scope.as_bytes());
    assert_eq!(b"azure", rewrapped.client.as_bytes());
}

#[test]
fn testRewrapOnAnUnknownReferenceThrows() {
    let store = default_store();
    let plaintext = plaintext_of(&store);
    let mut row = first_row(&store);
    row.reference = "nope".into();
    let rewrapped = DataKey::new(plaintext, row.wrapped.clone());
    assert_throws(
        DATA_KEY_NOT_FOUND,
        store.rewrap(&row, &rewrapped, b"default", false),
    );
}

#[test]
fn testRewrappingAKeyThatDoesNotMatchItsRowIsRefused() {
    let kms = in_memory();
    let store = store([("default", kms.clone())], "default");
    store.current(EMAIL).unwrap();
    let row = first_row(&store);
    let planted = [b'A'; 32];
    let wrapped = kms.encrypt(b"app", &planted, b"").unwrap();
    assert_throws(
        DECRYPTION_FAILED,
        store.rewrap(&row, &DataKey::new(planted, wrapped), b"default", false),
    );
    assert_eq!(row, first_row(&store));
}

#[test]
fn testAKeyIsBoundUnderTheFirstSecret() {
    let store = with_secrets(&["new", "old"]);
    let plaintext = plaintext_of(&store);
    let row = first_row(&store);
    let binding = StoredDataKey::binding_for(row.reference.as_bytes(), EMAIL, &plaintext, b"new");
    assert_eq!(binding, row.binding);
}

#[test]
fn testAKeyBoundBy820IsOnlyBoundAgainWhenTheRewrapAcceptsIt() {
    let store = with_secrets(&["secret"]);
    let plaintext = plaintext_of(&store);
    let mut row = first_row(&store);
    let id = row.reference.clone();
    let id = id.as_bytes();
    row.binding = StoredDataKey::v1_binding_for(id, EMAIL, &plaintext, b"secret");
    store.replace_row(row.clone());
    store.forget();

    assert_throws(DECRYPTION_FAILED, store.get(id));
    let rewrapped = || DataKey::new(plaintext.clone(), row.wrapped.clone());
    assert_throws(
        DECRYPTION_FAILED,
        store.rewrap(&row, &rewrapped(), b"default", false),
    );
    store.rewrap(&row, &rewrapped(), b"default", true).unwrap();
    let binding = StoredDataKey::binding_for(id, EMAIL, &plaintext, b"secret");
    assert_eq!(binding, first_row(&store).binding);
    assert_eq!(plaintext, key_of(&store.get(id).unwrap()).unwrap());
}

#[test]
fn testAMissingClientIsReportedLoudly() {
    assert_throws_message(
        LOGIC,
        "No KMS client named \"typo\" was given to the store; available: \"aws\".",
        store([("aws", open_ssl("app"))], "typo").current(EMAIL),
    );
}

fn migrating_store(azure: &Arc<OpenSslKms>) -> InMemoryDataKeyStore {
    store([("aws", open_ssl("app")), ("azure", azure.clone())], "aws")
}

#[test]
fn testARewrappedRowUnwrapsThroughItsNewClient() {
    let azure = open_ssl("app");
    let store = migrating_store(&azure);
    let plaintext = plaintext_of(&store);
    let row = first_row(&store);
    let wrapped = azure.encrypt(b"app", &plaintext, b"").unwrap();
    let rewrapped = DataKey::new(plaintext.clone(), wrapped);
    store.rewrap(&row, &rewrapped, b"azure", false).unwrap();
    store.forget();
    let handle = store.get(row.reference.as_bytes()).unwrap();
    assert_eq!(plaintext, key_of(&handle).unwrap());
}

#[test]
fn testARowClaimingTheWrongClientFailsToUnwrap() {
    let store = migrating_store(&open_ssl("app"));
    let plaintext = plaintext_of(&store);
    let row = first_row(&store);
    let rewrapped = DataKey::new(plaintext, row.wrapped.clone());
    store.rewrap(&row, &rewrapped, b"azure", false).unwrap();
    store.forget();
    assert_throws(DECRYPTION_FAILED, store.get(row.reference.as_bytes()));
}

#[test]
fn testARowWhoseKeyMaterialWasSwappedIsRefused() {
    let azure = open_ssl("app");
    let store = migrating_store(&azure);
    let plaintext = plaintext_of(&store);
    let row = first_row(&store);
    let other = azure.encrypt(b"app", &random(32), b"").unwrap();
    let rewrapped = DataKey::new(plaintext, other);
    store.rewrap(&row, &rewrapped, b"azure", false).unwrap();
    store.forget();
    assert_throws(DECRYPTION_FAILED, store.get(row.reference.as_bytes()));
}

#[test]
fn testAKeyThatDerivesCannotBackAStoreBindingNoContext() {
    assert_throws_message(
        RUNTIME,
        "missing 'context' for key derivation",
        store([("vault", Arc::new(DerivedKeyKms::new()))], "vault").current(EMAIL),
    );
}

#[test]
fn testAKeyThatDerivesBacksAStoreBindingItsWrappingContext() {
    let store = with_options(InMemoryDataKeyStoreOptions {
        bind_wrapping_context: true,
        ..store_options([("vault", Arc::new(DerivedKeyKms::new()))], "vault")
    });
    let handle = store.current(EMAIL).unwrap();
    let plaintext = key_of(&handle).unwrap();
    store.forget();
    let stored = store.get(handle.reference.as_bytes()).unwrap();
    assert_eq!(plaintext, key_of(&stored).unwrap());
}

#[test]
fn testTheContextAStoreWrapsWithIsWhatItStates() {
    let bound = with_options(InMemoryDataKeyStoreOptions {
        bind_wrapping_context: true,
        ..InMemoryDataKeyStoreOptions::default()
    });
    let reference = reference(&bound, EMAIL);
    let row = first_row(&bound);
    assert_eq!(
        StoredDataKey::wrapping_context_for(reference.as_bytes(), EMAIL),
        bound.wrapping_context_of(&row)
    );
    assert_eq!(b"", default_store().wrapping_context_of(&row).as_bytes());
}
