//! Port of Symfony\Component\Uid\Uuid47Transformer.php: `UUIDv7` <-> a
//! UUIDv4-looking UUID with the timestamp masked by SipHash-2-4.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/uid Uuid47Transformer.php

use std::hash::Hasher as _;

use sha2::Digest as _;
use siphasher::sip::SipHasher24;

use crate::abstract_uid::{AbstractUid as _, bin2hex, hex2bin, substr};
use crate::exception::{Error, Result};
use crate::uuid::{Uuid, UuidClass};

/// `Uuid47Transformer`.
#[derive(Clone)]
pub struct Uuid47Transformer {
    secret: [u8; 16],
}

impl std::fmt::Debug for Uuid47Transformer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // #[\SensitiveParameter]
        f.debug_struct("Uuid47Transformer").finish_non_exhaustive()
    }
}

impl Uuid47Transformer {
    /// `new Uuid47Transformer($secret)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a secret shorter than 16 bytes or
    /// made of one repeated byte.
    pub fn new(secret: &[u8]) -> Result<Self> {
        if secret.len() < 16 {
            return Err(Error::invalid_argument(
                "The secret must be at least 16 bytes.",
                None,
            ));
        }
        if secret.iter().all(|&b| b == secret[0]) {
            return Err(Error::invalid_argument(
                "The secret is trivially weak; use random_bytes(16) or a key derived from a passphrase via hash_hkdf().",
                None,
            ));
        }
        let mut key = [0; 16];
        if secret.len() == 16 {
            key.copy_from_slice(secret);
        } else {
            key.copy_from_slice(&sha2::Sha256::digest(secret)[..16]);
        }
        Ok(Self { secret: key })
    }

    /// `encode($uuid)`: a `UuidV7` to a `UuidV4`.
    ///
    /// # Errors
    ///
    /// `TypeError` (as `InvalidArgument`) for another class.
    pub fn encode(&self, uuid: &Uuid) -> Result<Uuid> {
        self.convert(uuid, UuidClass::V7, UuidClass::V4, '4')
    }

    /// `decode($uuid)`: a `UuidV4` back to its `UuidV7`.
    ///
    /// # Errors
    ///
    /// `TypeError` (as `InvalidArgument`) for another class.
    pub fn decode(&self, uuid: &Uuid) -> Result<Uuid> {
        self.convert(uuid, UuidClass::V4, UuidClass::V7, '7')
    }

    fn convert(&self, uuid: &Uuid, from: UuidClass, to: UuidClass, version: char) -> Result<Uuid> {
        if uuid.class() != from {
            return Err(Error::not_ported(format!(
                "Argument #1 ($uuid) must be of type {}, {} given",
                from.name(),
                uuid.class().name()
            )));
        }
        Uuid::new_of(
            to,
            Some(&transform(&uuid.to_rfc4122(), &self.secret, version)),
        )
    }
}

/// `Uuid47Transformer::transform()`.
fn transform(rfc4122: &str, secret: &[u8; 16], version: char) -> String {
    let mut bytes = hex2bin(&rfc4122.replace('-', "")).unwrap_or_default();
    let mut input = vec![bytes[6] & 0x0f, bytes[7], bytes[8] & 0x3f];
    input.extend_from_slice(&bytes[9..16]);

    let mut hasher = SipHasher24::new_with_key(secret);
    hasher.write(&input);
    let hash = hasher.finish().to_le_bytes();
    for i in 0..6 {
        bytes[i] ^= hash[5 - i];
    }
    let hex = bin2hex(&bytes);
    format!(
        "{}-{}-{version}{}",
        substr(&hex, 0, 8),
        substr(&hex, 8, 4),
        &rfc4122[15..]
    )
}
