//! Port of Symfony\Component\Cache\Marshaller\SodiumMarshaller.php
//! (feature `sodium`): encrypts the values another marshaller gives with
//! libsodium's sealed boxes (`sodium_crypto_box_seal()`, X25519 and
//! XSalsa20-Poly1305) for the public key of the first key pair, and
//! decrypts them with any of the key pairs. Key pairs are PHP's
//! `sodium_crypto_box_keypair()` strings: the 32-byte secret key, then
//! the 32-byte public key.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Marshaller/SodiumMarshaller.php

use std::sync::Arc;

use crypto_box::aead::OsRng;
use crypto_box::{KEY_SIZE, PublicKey, SecretKey};
use php2rs_compatibility_tools::value::{PhpString, Value};
use psr_cache::Throwable;

use crate::exception::Exception;
use crate::marshaller::{DefaultMarshaller, Marshalled, MarshallerInterface, PhpException};

/// `SODIUM_CRYPTO_BOX_KEYPAIRBYTES`.
const KEYPAIR_BYTES: usize = 2 * KEY_SIZE;

/// `class SodiumMarshaller`.
#[derive(Debug, Clone)]
pub struct SodiumMarshaller {
    decryption_keys: Vec<Vec<u8>>,
    marshaller: Arc<dyn MarshallerInterface>,
}

/// The `SodiumException` of a sodium function given a string of the
/// wrong length.
fn length_error(function: &str, argument: &str, constant: &str) -> Throwable {
    PhpException::thrown(
        "SodiumException",
        format!("{function}(): {argument} must be {constant} bytes long"),
    )
}

/// The secret and public keys of a key pair.
fn split_keypair(key_pair: &[u8], function: &str) -> Result<(SecretKey, PublicKey), Throwable> {
    if key_pair.len() != KEYPAIR_BYTES {
        let argument = if function == "sodium_crypto_box_publickey" {
            "Argument #1 ($key_pair)"
        } else {
            "Argument #2 ($key_pair)"
        };
        return Err(length_error(
            function,
            argument,
            "SODIUM_CRYPTO_BOX_KEYPAIRBYTES",
        ));
    }
    let mut secret = [0u8; KEY_SIZE];
    secret.copy_from_slice(&key_pair[..KEY_SIZE]);
    let mut public = [0u8; KEY_SIZE];
    public.copy_from_slice(&key_pair[KEY_SIZE..]);
    Ok((SecretKey::from(secret), PublicKey::from(public)))
}

/// `@sodium_crypto_box_seal_open($value, $keyPair)`: `None` where PHP
/// returns `false`. libsodium derives the nonce from the pair's own
/// public key, so a pair whose public key is not its secret key's opens
/// nothing.
///
/// # Errors
///
/// PHP's `SodiumException` for a key pair of the wrong length.
pub fn seal_open(value: &[u8], key_pair: &[u8]) -> Result<Option<Vec<u8>>, Throwable> {
    let (secret, public) = split_keypair(key_pair, "sodium_crypto_box_seal_open")?;
    if secret.public_key() != public {
        return Ok(None);
    }
    Ok(secret.unseal(value).ok())
}

impl SodiumMarshaller {
    /// `new SodiumMarshaller($decryptionKeys, $marshaller)`: the key at
    /// index 0 encrypts and decrypts, the others only decrypt; a
    /// `DefaultMarshaller` by default.
    ///
    /// # Errors
    ///
    /// Upstream's `InvalidArgumentException` without keys.
    pub fn new(
        decryption_keys: Vec<Vec<u8>>,
        marshaller: Option<Arc<dyn MarshallerInterface>>,
    ) -> Result<Self, Throwable> {
        if decryption_keys.is_empty() {
            return Err(Exception::invalid_argument(
                "At least one decryption key must be provided at index \"0\".",
            ));
        }
        Ok(Self {
            decryption_keys,
            marshaller: marshaller.unwrap_or_else(|| Arc::new(DefaultMarshaller::default())),
        })
    }

    /// `isSupported()`: the sealed boxes are always there.
    pub const fn is_supported() -> bool {
        true
    }
}

impl MarshallerInterface for SodiumMarshaller {
    fn marshall(&self, values: &[(Vec<u8>, Value)]) -> Result<Marshalled, Throwable> {
        let (_, encryption_key) = split_keypair(
            self.decryption_keys.first().map_or(&[][..], Vec::as_slice),
            "sodium_crypto_box_publickey",
        )?;

        let (values, failed) = self.marshaller.marshall(values)?;
        let mut encrypted_values = Vec::with_capacity(values.len());
        for (k, v) in values {
            let sealed = encryption_key
                .seal(&mut OsRng, v.as_bytes())
                .map_err(|e| PhpException::thrown("SodiumException", e.to_string()))?;
            encrypted_values.push((k, PhpString::from(sealed)));
        }
        Ok((encrypted_values, failed))
    }

    fn unmarshall(&self, value: &[u8]) -> Result<Value, Throwable> {
        if value.is_empty() {
            // an empty value carries no payload and tells session handlers
            // that no session exists
            return self.marshaller.unmarshall(value);
        }

        for k in &self.decryption_keys {
            if let Some(decrypted_value) = seal_open(value, k)? {
                return self.marshaller.unmarshall(&decrypted_value);
            }
        }

        Err(PhpException::thrown(
            "DomainException",
            "Failed to decrypt value.",
        ))
    }
}

/// `sodium_crypto_box_keypair()`: a new key pair.
pub fn keypair() -> Vec<u8> {
    let secret = SecretKey::generate(&mut OsRng);
    let mut pair = secret.to_bytes().to_vec();
    pair.extend_from_slice(secret.public_key().as_bytes());
    pair
}
