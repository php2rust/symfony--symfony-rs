//! `DataKeyHandle`.
//!
//! Upstream: symfony/key-management Tests/DataKeyHandleTest.php

use php2rs_rustfony_key_management::exception::LOGIC;
use php2rs_rustfony_key_management::{Ciphertext, DataKey, DataKeyHandle};

use crate::support::{assert_throws, assert_throws_message, key_of, plaintext};

fn data_key(plaintext: &str) -> DataKey {
    DataKey::new(plaintext, Ciphertext::new("wrapped", "app"))
}

fn handle(plaintext: &str) -> DataKeyHandle {
    DataKeyHandle::new("ref", &data_key(plaintext)).unwrap()
}

#[test]
fn testTheReferenceIsExposed() {
    assert_eq!(b"ref", handle("secret").reference.as_bytes());
}

#[test]
fn testUseReturnsTheConsumerResult() {
    let result = handle("secret").use_key(|k| Ok(k.to_ascii_uppercase()));
    assert_eq!(b"SECRET", &result.unwrap()[..]);
}

#[test]
fn testTheKeyStaysUsableAcrossCalls() {
    let handle = handle("secret");
    assert_eq!(b"secret", &key_of(&handle).unwrap()[..]);
    assert_eq!(b"secret", &key_of(&handle).unwrap()[..]);
    assert!(!handle.is_released());
}

#[test]
fn testTheKeyMovesOutOfTheDataKeyItComesFrom() {
    let data_key = data_key("secret");
    let handle = DataKeyHandle::new("ref", &data_key).unwrap();
    assert!(data_key.is_consumed());
    assert_eq!(b"secret", &key_of(&handle).unwrap()[..]);
}

#[test]
fn testAnEmptyKeyIsCarriedAsIs() {
    assert_eq!(b"", &key_of(&handle("")).unwrap()[..]);
}

#[test]
fn testDataKeyIsSingleUseWhereTheHandleIsNot() {
    let data_key = data_key("secret");
    plaintext(&data_key).unwrap();
    assert_throws(LOGIC, plaintext(&data_key));
}

#[test]
fn testAConsumedDataKeyCannotBackAHandle() {
    let data_key = data_key("secret");
    plaintext(&data_key).unwrap();
    assert_throws_message(
        LOGIC,
        "already been consumed",
        DataKeyHandle::new("ref", &data_key),
    );
}

#[test]
fn testReleaseWipesThePlaintext() {
    let handle = handle("secret");
    handle.release();
    assert!(handle.is_released());
}

#[test]
fn testReleaseIsIdempotent() {
    let handle = handle("secret");
    handle.release();
    handle.release();
    assert!(handle.is_released());
}

#[test]
fn testUseAfterReleaseThrows() {
    let handle = handle("secret");
    handle.release();
    assert_throws_message(LOGIC, "already been released", key_of(&handle));
}
