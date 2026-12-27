//! The tests of the keys in the application itself.
//!
//! Upstream: none

mod open_ssl_kms_factory_test;
mod open_ssl_kms_test;
mod sealed_box_kms_factory_test;
mod sealed_box_kms_test;
mod sodium_envelope_encrypter_test;
mod sodium_kms_factory_test;
mod sodium_kms_test;

use crypto_box::SecretKey;
use crypto_box::aead::OsRng;

/// `sodium_crypto_box_keypair()`: the secret key, then the public key.
pub fn keypair() -> Vec<u8> {
    let secret = SecretKey::generate(&mut OsRng);
    [secret.to_bytes(), *secret.public_key().as_bytes()].concat()
}

/// `sodium_crypto_box_publickey($keypair)`.
fn public_key(keypair: &[u8]) -> &[u8] {
    &keypair[32..]
}
