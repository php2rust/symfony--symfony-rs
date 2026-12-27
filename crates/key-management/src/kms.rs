//! Port of Symfony\Component\KeyManagement\EncrypterInterface.php,
//! DecrypterInterface.php and DataKeyGeneratorInterface.php: what a KMS
//! client can do.
//!
//! PHP reads the capabilities of a client with `instanceof`. Here a client
//! that encrypts and decrypts is a [`KmsInterface`], and it says with
//! [`KmsInterface::data_key_kms`] that it also generates data keys.
//!
//! The associated data (AAD) is protected but not encrypted: opaque bytes
//! that must be the same when the value is decrypted. A backend that cannot
//! bind them refuses them with an `UnsupportedOperationException`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management EncrypterInterface.php DecrypterInterface.php DataKeyGeneratorInterface.php

use std::fmt;
use std::sync::Arc;

use crate::ciphertext::Ciphertext;
use crate::data_key::DataKey;
use crate::exception::Result;

/// `interface EncrypterInterface`.
pub trait EncrypterInterface: fmt::Debug + Send + Sync {
    /// `encrypt($keyId, $plaintext, $aad)`.
    ///
    /// # Errors
    ///
    /// `KeyNotFoundException` for an unknown key,
    /// `UnsupportedOperationException` for an AAD that the backend cannot
    /// bind, `RuntimeException` for any other failure of the backend.
    fn encrypt(&self, key_id: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Ciphertext>;
}

/// `interface DecrypterInterface`.
pub trait DecrypterInterface: fmt::Debug + Send + Sync {
    /// `decrypt($ciphertext, $aad)`.
    ///
    /// # Errors
    ///
    /// `DecryptionFailedException` for an invalid ciphertext, an unknown
    /// key or another AAD, `UnsupportedOperationException` for an AAD that
    /// the backend cannot bind, `RuntimeException` for any other failure.
    fn decrypt(&self, ciphertext: &Ciphertext, aad: &[u8]) -> Result<Vec<u8>>;
}

/// `interface DataKeyGeneratorInterface`: a backend that makes the data
/// keys of envelope encryption. All shipped backends take the lengths 16,
/// 32 and 64.
pub trait DataKeyGeneratorInterface: fmt::Debug + Send + Sync {
    /// `generateDataKey($keyId, $length, $aad)`: a new data key of `length`
    /// bytes, in plaintext and wrapped by the master key.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a length out of the backend's range,
    /// and what [`EncrypterInterface::encrypt`] gives.
    fn generate_data_key(&self, key_id: &[u8], length: i64, aad: &[u8]) -> Result<DataKey>;

    /// `wrapDataKey($keyId, $dataKey, $aad)`: wraps a data key that the
    /// caller has, for [`Self::unwrap_data_key`] to read.
    ///
    /// # Errors
    ///
    /// What [`EncrypterInterface::encrypt`] gives.
    fn wrap_data_key(&self, key_id: &[u8], data_key: &[u8], aad: &[u8]) -> Result<Ciphertext>;

    /// `unwrapDataKey($wrapped, $aad)`.
    ///
    /// # Errors
    ///
    /// What [`DecrypterInterface::decrypt`] gives.
    fn unwrap_data_key(&self, wrapped: &Ciphertext, aad: &[u8]) -> Result<DataKey>;
}

/// `EncrypterInterface&DecrypterInterface`: a KMS client.
pub trait KmsInterface: EncrypterInterface + DecrypterInterface {
    /// `$kms::class`.
    fn class(&self) -> &str;

    /// `$kms instanceof DataKeyGeneratorInterface`: the client itself, when
    /// it generates data keys.
    fn data_key_kms(self: Arc<Self>) -> Option<Arc<dyn DataKeyKms>>;

    /// `$kms instanceof TraceableKms ? $kms->getKms() : null`: the client
    /// that this one traces.
    fn traced_kms(&self) -> Option<Arc<dyn KmsInterface>> {
        None
    }
}

/// `DataKeyGeneratorInterface&DecrypterInterface&EncrypterInterface`: a
/// client that does everything.
pub trait DataKeyKms: KmsInterface + DataKeyGeneratorInterface {}

impl<T: KmsInterface + DataKeyGeneratorInterface> DataKeyKms for T {}

/// What `generateDataKey()` of a backend that wraps its data keys itself
/// does: `length` random bytes, encrypted.
///
/// # Errors
///
/// `InvalidArgumentException` for less than 16 bytes, and what
/// [`EncrypterInterface::encrypt`] gives.
pub fn generate_locally(
    kms: &impl EncrypterInterface,
    key_id: &[u8],
    length: i64,
    aad: &[u8],
) -> Result<DataKey> {
    let length = data_key_length(length)?;
    let plaintext = crate::crypto::random_bytes(length)?;
    let wrapped = kms.encrypt(key_id, &plaintext, aad)?;
    Ok(DataKey::new(plaintext, wrapped))
}

/// The check of a data key length that most backends make.
///
/// # Errors
///
/// `InvalidArgumentException` for less than 16 bytes.
pub fn data_key_length(length: i64) -> Result<usize> {
    usize::try_from(length)
        .ok()
        .filter(|length| *length >= 16)
        .ok_or_else(|| {
            crate::exception::invalid_argument(format!(
                "Data key length must be at least 16 bytes, {length} given."
            ))
        })
}
