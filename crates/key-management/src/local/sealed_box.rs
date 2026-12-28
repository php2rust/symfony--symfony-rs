//! Port of Symfony\Component\KeyManagement\Local\SealedBoxKms.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

use std::sync::Arc;

use crypto_box::aead::OsRng;
use crypto_box::{PublicKey, SecretKey};
use php2rs_compatibility_tools::value::Thrown;

use super::{data_keys_by_encryption, mask_unknown_key};
use crate::ciphertext::Ciphertext;
use crate::data_key::DataKey;
use crate::exception::{
    Result, decryption_failed, invalid_argument, invalid_argument_from, text, unsupported_operation,
};
use crate::key_loader::KeyLoaderInterface;
use crate::kms::{
    DataKeyGeneratorInterface, DataKeyKms, DecrypterInterface, EncrypterInterface, KmsInterface,
    generate_locally,
};

const PUBLIC_KEY_BYTES: usize = 32;
const KEY_PAIR_BYTES: usize = 64;

/// The points of small order that libsodium refuses, without their top
/// bit: they give a shared secret that everybody knows.
const SMALL_ORDER: [[u8; 32]; 7] = [
    [0; 32],
    field_element(1, 0, 0),
    [
        0xe0, 0xeb, 0x7a, 0x7c, 0x3b, 0x41, 0xb8, 0xae, 0x16, 0x56, 0xe3, 0xfa, 0xf1, 0x9f, 0xc4,
        0x6a, 0xda, 0x09, 0x8d, 0xeb, 0x9c, 0x32, 0xb1, 0xfd, 0x86, 0x62, 0x05, 0x16, 0x5f, 0x49,
        0xb8, 0x00,
    ],
    [
        0x5f, 0x9c, 0x95, 0xbc, 0xa3, 0x50, 0x8c, 0x24, 0xb1, 0xd0, 0xb1, 0x55, 0x9c, 0x83, 0xef,
        0x5b, 0x04, 0x44, 0x5c, 0xc4, 0x58, 0x1c, 0x8e, 0x86, 0xd8, 0x22, 0x4e, 0xdd, 0xd0, 0x9f,
        0x11, 0x57,
    ],
    // p - 1, p and p + 1, for p = 2^255 - 19.
    field_element(0xec, 0xff, 0x7f),
    field_element(0xed, 0xff, 0x7f),
    field_element(0xee, 0xff, 0x7f),
];

/// A number with these first, middle and last bytes, in little endian.
const fn field_element(first: u8, middle: u8, last: u8) -> [u8; 32] {
    let mut bytes = [middle; 32];
    bytes[0] = first;
    bytes[31] = last;
    bytes
}

fn has_small_order(public_key: &[u8; 32]) -> bool {
    let mut point = *public_key;
    point[31] &= 0x7f;
    SMALL_ORDER.contains(&point)
}

/// `final class SealedBoxKms`: anonymous public-key encryption, Curve25519
/// with XSalsa20-Poly1305 (`sodium_crypto_box_seal()`).
///
/// A key is a 32-byte public key, which only encrypts, or a 64-byte key
/// pair, the secret key first. Who has the public key can write a valid
/// ciphertext, so that decryption says nothing about the writer. The
/// primitive has no associated data.
#[derive(Debug, Clone)]
pub struct SealedBoxKms {
    keys: Arc<dyn KeyLoaderInterface>,
}

impl SealedBoxKms {
    /// `SealedBoxKms::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\Local\\SealedBoxKms";

    /// `new SealedBoxKms($keys)`.
    pub fn new(keys: Arc<dyn KeyLoaderInterface>) -> Self {
        Self { keys }
    }

    /// `loadPublicKey($keyId)`.
    fn load_public_key(&self, key_id: &[u8]) -> Result<[u8; PUBLIC_KEY_BYTES]> {
        let material = self.keys.load(key_id)?;
        let public_key = match material.len() {
            PUBLIC_KEY_BYTES => material.first_chunk(),
            KEY_PAIR_BYTES => material.last_chunk(),
            _ => None,
        };
        public_key.copied().ok_or_else(|| {
            invalid_argument(text(&[
                b"Key \"",
                key_id,
                format!(
                    "\" must be either a {PUBLIC_KEY_BYTES}-byte public key or a {KEY_PAIR_BYTES}-byte keypair, {} bytes given.",
                    material.len()
                )
                .as_bytes(),
            ]))
        })
    }
}

fn refuse_aad(aad: &[u8]) -> Result<()> {
    if aad.is_empty() {
        return Ok(());
    }
    Err(unsupported_operation(
        "SealedBoxKms does not support additional authenticated data.",
    ))
}

/// `sodium_crypto_box_seal_open($blob, $keyPair)`: `None` for `false`.
fn seal_open(blob: &[u8], key_pair: &[u8]) -> Option<Vec<u8>> {
    let ephemeral: &[u8; 32] = blob.first_chunk()?;
    let (secret, public) = key_pair.split_first_chunk::<32>()?;
    let secret = SecretKey::from(*secret);
    // A box for the public key of the pair cannot be opened with the secret
    // key of another one.
    if has_small_order(ephemeral) || secret.public_key().as_bytes() != public {
        return None;
    }
    secret.unseal(blob).ok()
}

impl EncrypterInterface for SealedBoxKms {
    fn encrypt(&self, key_id: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        refuse_aad(aad)?;
        let public_key = self.load_public_key(key_id)?;
        let sealed = (!has_small_order(&public_key))
            .then(|| PublicKey::from(public_key).seal(&mut OsRng, plaintext).ok())
            .flatten()
            .ok_or_else(|| {
                invalid_argument_from(
                    text(&[b"Key \"", key_id, b"\" is not a valid X25519 public key."]),
                    Thrown::new("SodiumException", "internal error", 0),
                )
            })?;
        Ok(Ciphertext::new(sealed, key_id))
    }
}

impl DecrypterInterface for SealedBoxKms {
    fn decrypt(&self, ciphertext: &Ciphertext, aad: &[u8]) -> Result<Vec<u8>> {
        refuse_aad(aad)?;
        let material = self
            .keys
            .load(ciphertext.key_id.as_bytes())
            .map_err(mask_unknown_key)?;
        (material.len() == KEY_PAIR_BYTES)
            .then(|| seal_open(ciphertext.blob.as_bytes(), &material))
            .flatten()
            .ok_or_else(|| decryption_failed(None))
    }
}

data_keys_by_encryption!(SealedBoxKms);
