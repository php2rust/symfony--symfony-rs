//! What the tests share.
//!
//! Upstream: none

use std::fmt::Debug;
use std::sync::Arc;

use crypto_box::SecretKey;
use crypto_box::aead::OsRng;
use php2rs_compatibility_tools::value::Thrown;
use symfony_key_management::crypto::random_bytes;
use symfony_key_management::exception::{Result, is_a};
use symfony_key_management::key_loader::InMemoryKeyLoader;
use symfony_key_management::local::OpenSslKms;

/// `expectException($class)`.
#[track_caller]
pub fn assert_throws<T: Debug>(class: &str, result: Result<T>) -> Thrown {
    let e = result.unwrap_err();
    assert!(is_a(&e, class), "{class} expected, got {e:?}");
    e
}

/// `expectException($class)` and `expectExceptionMessage($message)`.
#[track_caller]
pub fn assert_throws_message<T: Debug>(class: &str, message: &str, result: Result<T>) {
    let e = assert_throws(class, result);
    let given = e.message.to_string_lossy();
    assert!(
        given.contains(message),
        "{message:?} expected, got {given:?}"
    );
}

/// `random_bytes(32)`.
pub fn random_key() -> Vec<u8> {
    random_bytes(32).unwrap()
}

/// `new OpenSslKms(new InMemoryKeyLoader($keys))`.
pub fn open_ssl_kms<const N: usize>(keys: [(&str, Vec<u8>); N]) -> OpenSslKms {
    OpenSslKms::new(Arc::new(InMemoryKeyLoader::new(keys)))
}

/// `sodium_crypto_box_keypair()`: the secret key, then the public key.
pub fn box_keypair() -> Vec<u8> {
    let secret = SecretKey::generate(&mut OsRng);
    [secret.to_bytes(), *secret.public_key().as_bytes()].concat()
}
