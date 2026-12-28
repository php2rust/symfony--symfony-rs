//! Port of Symfony\Component\KeyManagement\DataKey.php and
//! DataKeyHandle.php: a data key in plaintext, used once or for as long as
//! a store holds it.
//!
//! PHP's `use()` is [`DataKey::use_key`]: `use` is a word of Rust. A
//! consumer borrows the key, so it can only keep a copy that it makes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management DataKey.php DataKeyHandle.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::ciphertext::Ciphertext;
use crate::exception::{Result, logic};
use crate::key_material::{KeyMaterial, not_serializable};

/// `final class DataKey`: a fresh data key, in plaintext for one use and
/// wrapped by the KMS to be stored.
#[derive(Debug)]
pub struct DataKey {
    /// The wrapped form.
    pub wrapped: Ciphertext,
    material: KeyMaterial,
}

impl DataKey {
    /// `DataKey::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\DataKey";

    /// `new DataKey($plaintext, $wrapped)`.
    pub fn new(plaintext: impl Into<Vec<u8>>, wrapped: Ciphertext) -> Self {
        Self {
            wrapped,
            material: KeyMaterial::new(plaintext.into()),
        }
    }

    /// `use($consumer)`: gives the plaintext to `consumer`, then wipes it,
    /// also when the consumer fails.
    ///
    /// # Errors
    ///
    /// `LogicException` when the key was used before, or what `consumer`
    /// gives.
    pub fn use_key<T>(&self, consumer: impl FnOnce(&[u8]) -> Result<T>) -> Result<T> {
        let Some(material) = self.material.get() else {
            return Err(logic("The data key plaintext has already been consumed."));
        };
        let result = consumer(&material);
        self.material.wipe();
        result
    }

    /// `isConsumed()`.
    pub fn is_consumed(&self) -> bool {
        !self.material.is_kept()
    }
}

impl PhpObject for DataKey {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::from_iter([("wrapped", Value::string(self.wrapped.blob.clone()))])
    }

    fn serialize_exception(&self) -> Option<Thrown> {
        Some(not_serializable(Self::CLASS))
    }
}

/// `final class DataKeyHandle`: a data key that stays usable until the
/// store that gave it releases it.
#[derive(Debug)]
pub struct DataKeyHandle {
    /// The stored data key that this one is; opaque bytes.
    pub reference: PhpString,
    material: KeyMaterial,
}

impl DataKeyHandle {
    /// `DataKeyHandle::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\DataKeyHandle";

    /// `new DataKeyHandle($reference, $dataKey)`: takes the plaintext out
    /// of `data_key`, which is consumed.
    ///
    /// # Errors
    ///
    /// `LogicException` when the data key was used before.
    pub fn new(reference: impl Into<PhpString>, data_key: &DataKey) -> Result<Self> {
        Ok(Self {
            reference: reference.into(),
            material: KeyMaterial::new(data_key.use_key(|plaintext| Ok(plaintext.to_vec()))?),
        })
    }

    /// `use($consumer)`: gives the plaintext to `consumer` and keeps it for
    /// the next call.
    ///
    /// # Errors
    ///
    /// `LogicException` when the handle was released, or what `consumer`
    /// gives.
    pub fn use_key<T>(&self, consumer: impl FnOnce(&[u8]) -> Result<T>) -> Result<T> {
        let Some(material) = self.material.get() else {
            return Err(logic("The data key handle has already been released."));
        };
        consumer(&material)
    }

    /// `release()`: wipes the plaintext now.
    pub fn release(&self) {
        self.material.wipe();
    }

    /// `isReleased()`.
    pub fn is_released(&self) -> bool {
        !self.material.is_kept()
    }
}

impl PhpObject for DataKeyHandle {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::from_iter([("reference", Value::string(self.reference.clone()))])
    }

    fn serialize_exception(&self) -> Option<Thrown> {
        Some(not_serializable(Self::CLASS))
    }
}
