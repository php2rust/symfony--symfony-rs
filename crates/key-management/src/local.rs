//! Port of Symfony\Component\KeyManagement\Local\*.php: the backends whose
//! keys are next to the application.
//!
//! PHP checks that the openssl and sodium extensions are loaded: the
//! ciphers here are Rust crates, which are always there.
//!
//! When a value is decrypted, an unknown key gives the same
//! `DecryptionFailedException` as a changed ciphertext, so that nobody can
//! ask which keys exist.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management Local/OpenSslKms.php Local/OpenSslKmsFactory.php Local/SodiumKms.php Local/SodiumKmsFactory.php Local/SealedBoxKms.php Local/SealedBoxKmsFactory.php Local/DsnKeyLoaders.php

mod dsn_key_loaders;
mod sealed_box;

use std::sync::Arc;

use chacha20poly1305::aead::{Aead as _, Payload};
use chacha20poly1305::{KeyInit as _, XChaCha20Poly1305, XNonce};
use zeroize::Zeroizing;

pub use self::dsn_key_loaders::{OpenSslKmsFactory, SealedBoxKmsFactory, SodiumKmsFactory};
pub use self::sealed_box::SealedBoxKms;
use crate::ciphertext::Ciphertext;
use crate::crypto::{aes_256_gcm_open, aes_256_gcm_seal, random_bytes};
use crate::data_key::DataKey;
use crate::exception::{
    KEY_NOT_FOUND, Result, decryption_failed, invalid_argument, is_a, runtime, text,
};
use crate::key_loader::KeyLoaderInterface;
use crate::kms::{
    DataKeyGeneratorInterface, DataKeyKms, DecrypterInterface, EncrypterInterface, KmsInterface,
    generate_locally,
};

const VERSION: u8 = 0x01;
const KEY_BYTES: usize = 32;
const TAG_BYTES: usize = 16;

/// The key of a local AEAD.
fn lookup(keys: &dyn KeyLoaderInterface, key_id: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    let material = keys.load(key_id)?;
    if material.len() != KEY_BYTES {
        return Err(invalid_argument(text(&[
            b"Key \"",
            key_id,
            format!(
                "\" must be exactly {KEY_BYTES} bytes long, {} given.",
                material.len()
            )
            .as_bytes(),
        ])));
    }
    Ok(material)
}

/// Hides a `KeyNotFoundException` from who decrypts.
fn mask_unknown_key(
    error: php2rs_compatibility_tools::value::Thrown,
) -> php2rs_compatibility_tools::value::Thrown {
    if is_a(&error, KEY_NOT_FOUND) {
        decryption_failed(None)
    } else {
        error
    }
}

/// The nonce, and the rest, of a blob `[0x01][nonce][rest]`.
fn read_blob(blob: &[u8], nonce_bytes: usize) -> Option<(&[u8], &[u8])> {
    let (version, rest) = blob.split_first()?;
    let (nonce, rest) = rest.split_at_checked(nonce_bytes)?;
    (*version == VERSION && rest.len() >= TAG_BYTES).then_some((nonce, rest))
}

/// The capabilities that the three local backends share: they wrap a data
/// key as they encrypt any other value.
macro_rules! data_keys_by_encryption {
    ($kms:ty) => {
        impl DataKeyGeneratorInterface for $kms {
            fn generate_data_key(&self, key_id: &[u8], length: i64, aad: &[u8]) -> Result<DataKey> {
                generate_locally(self, key_id, length, aad)
            }

            fn wrap_data_key(
                &self,
                key_id: &[u8],
                data_key: &[u8],
                aad: &[u8],
            ) -> Result<Ciphertext> {
                self.encrypt(key_id, data_key, aad)
            }

            fn unwrap_data_key(&self, wrapped: &Ciphertext, aad: &[u8]) -> Result<DataKey> {
                Ok(DataKey::new(self.decrypt(wrapped, aad)?, wrapped.clone()))
            }
        }

        impl KmsInterface for $kms {
            fn class(&self) -> &str {
                Self::CLASS
            }

            fn data_key_kms(self: Arc<Self>) -> Option<Arc<dyn DataKeyKms>> {
                Some(self)
            }
        }
    };
}
use data_keys_by_encryption;

/// `final class OpenSslKms`: AES-256-GCM.
///
/// The blob is `[0x01][12-byte IV][16-byte tag][ciphertext]`. The IV is
/// random, so NIST SP 800-38D limits a key to 2^32 encryptions, and each
/// wrapped data key is one; [`SodiumKms`] does not have this limit.
#[derive(Debug, Clone)]
pub struct OpenSslKms {
    keys: Arc<dyn KeyLoaderInterface>,
}

impl OpenSslKms {
    /// `OpenSslKms::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\Local\\OpenSslKms";
    const IV_BYTES: usize = 12;

    /// `new OpenSslKms($keys)`.
    pub fn new(keys: Arc<dyn KeyLoaderInterface>) -> Self {
        Self { keys }
    }
}

impl EncrypterInterface for OpenSslKms {
    fn encrypt(&self, key_id: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        let key = lookup(&*self.keys, key_id)?;
        let iv = random_bytes(Self::IV_BYTES)?;
        let (ciphertext, tag) = aes_256_gcm_seal(plaintext, &key, &iv, aad)
            .ok_or_else(|| runtime("OpenSSL encryption failed."))?;
        Ok(Ciphertext::new(
            [&[VERSION], &iv[..], &tag, &ciphertext].concat(),
            key_id,
        ))
    }
}

impl DecrypterInterface for OpenSslKms {
    fn decrypt(&self, ciphertext: &Ciphertext, aad: &[u8]) -> Result<Vec<u8>> {
        let key = lookup(&*self.keys, ciphertext.key_id.as_bytes()).map_err(mask_unknown_key)?;
        read_blob(ciphertext.blob.as_bytes(), Self::IV_BYTES)
            .and_then(|(iv, rest)| {
                let (tag, sealed) = rest.split_at_checked(TAG_BYTES)?;
                aes_256_gcm_open(sealed, &key, iv, tag, aad)
            })
            .ok_or_else(|| decryption_failed(None))
    }
}

data_keys_by_encryption!(OpenSslKms);

/// `final class SodiumKms`: XChaCha20-Poly1305-IETF with random nonces.
///
/// The blob is `[0x01][24-byte nonce][ciphertext and 16-byte tag]`.
#[derive(Debug, Clone)]
pub struct SodiumKms {
    keys: Arc<dyn KeyLoaderInterface>,
}

impl SodiumKms {
    /// `SodiumKms::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\Local\\SodiumKms";
    const NONCE_BYTES: usize = 24;

    /// `new SodiumKms($keys)`.
    pub fn new(keys: Arc<dyn KeyLoaderInterface>) -> Self {
        Self { keys }
    }
}

impl EncrypterInterface for SodiumKms {
    fn encrypt(&self, key_id: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        let key = lookup(&*self.keys, key_id)?;
        let nonce = random_bytes(Self::NONCE_BYTES)?;
        let sealed = XChaCha20Poly1305::new_from_slice(&key)
            .ok()
            .zip(XNonce::try_from(&nonce[..]).ok())
            .and_then(|(cipher, nonce)| {
                let payload = Payload {
                    msg: plaintext,
                    aad,
                };
                cipher.encrypt(&nonce, payload).ok()
            })
            .ok_or_else(|| {
                php2rs_compatibility_tools::value::Thrown::new(
                    "SodiumException",
                    "internal error",
                    0,
                )
            })?;
        Ok(Ciphertext::new(
            [&[VERSION], &nonce[..], &sealed].concat(),
            key_id,
        ))
    }
}

impl DecrypterInterface for SodiumKms {
    fn decrypt(&self, ciphertext: &Ciphertext, aad: &[u8]) -> Result<Vec<u8>> {
        let key = lookup(&*self.keys, ciphertext.key_id.as_bytes()).map_err(mask_unknown_key)?;
        read_blob(ciphertext.blob.as_bytes(), Self::NONCE_BYTES)
            .and_then(|(nonce, sealed)| {
                let cipher = XChaCha20Poly1305::new_from_slice(&key).ok()?;
                let nonce = XNonce::try_from(nonce).ok()?;
                cipher.decrypt(&nonce, Payload { msg: sealed, aad }).ok()
            })
            .ok_or_else(|| decryption_failed(None))
    }
}

data_keys_by_encryption!(SodiumKms);
