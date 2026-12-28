//! `DataKey`.
//!
//! Upstream: symfony/key-management Tests/DataKeyTest.php

use php2rs_rustfony_key_management::exception::LOGIC;
use php2rs_rustfony_key_management::{Ciphertext, DataKey};

use crate::support::{assert_throws_message, foreign, plaintext};

fn data_key() -> DataKey {
    DataKey::new("s3cret", Ciphertext::new("wrapped", "kid"))
}

#[test]
fn testUseReturnsTheClosureResultAndConsumesThePlaintext() {
    let data_key = DataKey::new("s3cret-bytes", Ciphertext::new("wrapped", "kid"));
    let result = data_key.use_key(|p| Ok(p.iter().rev().copied().collect::<Vec<u8>>()));
    assert_eq!(b"setyb-terc3s", &result.unwrap()[..]);
    assert!(data_key.is_consumed());
}

#[test]
fn testUseRejectsAlreadyConsumedKey() {
    let data_key = data_key();
    plaintext(&data_key).unwrap();
    assert_throws_message(LOGIC, "already been consumed", plaintext(&data_key));
}

#[test]
fn testUseWipesOnException() {
    let data_key = data_key();
    let result = data_key.use_key(|_| Err::<(), _>(foreign("DomainException", "")));
    assert_eq!("DomainException", result.unwrap_err().class);
    assert!(data_key.is_consumed());
}

#[test]
fn testFreshDataKeyIsNotConsumed() {
    assert!(!data_key().is_consumed());
}

#[test]
fn testWrappedFormStaysAccessibleAfterConsumption() {
    let data_key = data_key();
    plaintext(&data_key).unwrap();
    assert_eq!(b"wrapped", data_key.wrapped.blob.as_bytes());
    assert_eq!(b"kid", data_key.wrapped.key_id.as_bytes());
}
