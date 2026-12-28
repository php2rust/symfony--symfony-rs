//! Port of Symfony\Component\KeyManagement\BlindIndexInterface.php,
//! BlindIndex.php, StoredKeyBlindIndex.php and `BlindIndex\*.php`: a keyed
//! digest of a value, to find the rows whose encrypted column has it.
//!
//! Encryption is randomized, so `WHERE email = ?` never matches. A blind
//! index in a second column gives equal tags for equal values. It leaks
//! which rows share a value and how often each occurs: index what has many
//! distinct values. The key never rotates: a new key matches no tag that
//! was written before.
//!
//! PHP's `AbstractBlindIndex` is a private helper of the two indexes here.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management BlindIndexInterface.php BlindIndex.php StoredKeyBlindIndex.php BlindIndex/AbstractBlindIndex.php BlindIndex/AlgorithmInterface.php BlindIndex/Blake2b.php BlindIndex/CoveringProjectionInterface.php BlindIndex/HmacSha256.php BlindIndex/ProjectionInterface.php BlindIndex/Projection/Email.php BlindIndex/Projection/EmailDomain.php BlindIndex/Projection/Verbatim.php

mod projection;

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use blake2::Blake2bMac;
use blake2::digest::consts::U32;
use blake2::digest::{KeyInit as _, Mac as _};
use php2rs_compatibility_tools::value::PhpString;
use php2rs_compatibility_tools::value::url::bin2hex;
use zeroize::Zeroizing;

pub use self::projection::{Email, EmailDomain, Verbatim};
use crate::ciphertext::Ciphertext;
use crate::crypto::{hkdf_sha256, hmac_sha256};
use crate::data_key::DataKeyHandle;
use crate::data_key_store::DataKeyStoreInterface;
use crate::exception::{Result, invalid_argument, logic};
use crate::kms::DataKeyGeneratorInterface;

const TAG_INFO: &[u8] = b"symfony/key-management/blind-index/v1/";

/// `interface BlindIndexInterface`.
pub trait BlindIndexInterface: fmt::Debug + Send + Sync {
    /// `of($value)`: the tag that an equality search needs, 64 lowercase
    /// hexadecimal characters.
    ///
    /// # Errors
    ///
    /// `LogicException` when the projection covers several forms of a
    /// value, or when the algorithm gives a tag of another width.
    fn of(&self, value: &[u8]) -> Result<String>;

    /// `allOf($value)`: a tag for each form that a covering projection
    /// gives, or the one tag of [`Self::of`].
    ///
    /// # Errors
    ///
    /// `LogicException` when the algorithm gives a tag of another width.
    fn all_of(&self, value: &[u8]) -> Result<Vec<String>>;
}

/// `interface ProjectionInterface`: what of a value an index covers, when
/// the value is written and when it is searched.
pub trait ProjectionInterface: fmt::Debug + Send + Sync {
    /// `$projection::class`.
    fn class(&self) -> &str;

    /// `project($value)`.
    fn project(&self, value: &[u8]) -> PhpString;
}

/// `interface CoveringProjectionInterface`: a projection with several
/// forms of one value, such as each prefix of a name.
pub trait CoveringProjectionInterface: fmt::Debug + Send + Sync {
    /// `$projection::class`.
    fn class(&self) -> &str;

    /// `cover($value)`.
    fn cover(&self, value: &[u8]) -> Vec<PhpString>;
}

/// `ProjectionInterface|CoveringProjectionInterface`.
#[derive(Debug, Clone)]
pub enum Projection {
    Single(Arc<dyn ProjectionInterface>),
    Covering(Arc<dyn CoveringProjectionInterface>),
}

impl<T: ProjectionInterface + 'static> From<T> for Projection {
    fn from(projection: T) -> Self {
        Self::Single(Arc::new(projection))
    }
}

impl From<Arc<dyn CoveringProjectionInterface>> for Projection {
    fn from(projection: Arc<dyn CoveringProjectionInterface>) -> Self {
        Self::Covering(projection)
    }
}

/// `interface AlgorithmInterface`: the keyed function of the tags. It must
/// be pseudo-random and collision-resistant. It is a part of the stored
/// format, so the application chooses it.
pub trait AlgorithmInterface: fmt::Debug + Send + Sync {
    /// `$algorithm::class`.
    fn class(&self) -> &str;

    /// `tag($value, $key)`: the raw tag, [`TAG_BYTES`] long, under a key of
    /// 32 bytes.
    fn tag(&self, value: &[u8], key: &[u8]) -> Vec<u8>;
}

/// `AlgorithmInterface::TAG_BYTES`.
pub const TAG_BYTES: usize = 32;

/// `final class HmacSha256`: the default algorithm.
#[derive(Debug, Clone, Copy, Default)]
pub struct HmacSha256;

impl AlgorithmInterface for HmacSha256 {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\KeyManagement\\BlindIndex\\HmacSha256"
    }

    fn tag(&self, value: &[u8], key: &[u8]) -> Vec<u8> {
        hmac_sha256(value, key).to_vec()
    }
}

/// `final class Blake2b`: keyed `BLAKE2b`, faster than [`HmacSha256`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Blake2b;

impl AlgorithmInterface for Blake2b {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\KeyManagement\\BlindIndex\\Blake2b"
    }

    fn tag(&self, value: &[u8], key: &[u8]) -> Vec<u8> {
        // Only a key of more than 64 bytes is refused; the index gives 32.
        Blake2bMac::<U32>::new_from_slice(key).map_or_else(
            |_| Vec::new(),
            |mut mac| {
                mac.update(value);
                mac.finalize().into_bytes().to_vec()
            },
        )
    }
}

/// `abstract class AbstractBlindIndex`: all but how the key is opened.
#[derive(Debug)]
struct Index {
    name: PhpString,
    projection: Projection,
    algorithm: Arc<dyn AlgorithmInterface>,
    /// The index key. The handle of a store belongs to the store, which can
    /// release it: it is then opened again.
    handle: Mutex<Option<Arc<DataKeyHandle>>>,
}

impl Index {
    fn new(
        name: PhpString,
        projection: Projection,
        algorithm: Option<Arc<dyn AlgorithmInterface>>,
    ) -> Result<Self> {
        if name.as_bytes().is_empty() {
            return Err(invalid_argument(
                "A blind index must be named, since the name is what separates its tags from those of every other index over the same data key.",
            ));
        }
        Ok(Self {
            name,
            projection,
            algorithm: algorithm.unwrap_or_else(|| Arc::new(HmacSha256)),
            handle: Mutex::new(None),
        })
    }

    fn of(
        &self,
        class: &str,
        value: &[u8],
        open: impl FnOnce() -> Result<Arc<DataKeyHandle>>,
    ) -> Result<String> {
        if let Projection::Covering(projection) = &self.projection {
            return Err(logic(format!(
                "The projection \"{}\" covers several forms of a value, which \"{class}::of()\" cannot answer with one tag: read them with \"allOf()\".",
                projection.class()
            )));
        }
        // A projection of one form gives one tag.
        Ok(self.all_of(value, open)?.pop().unwrap_or_default())
    }

    /// The tags are made under a subkey that the name of the index gives,
    /// so that two indexes over one data key never share a tag. The subkey
    /// lives for one call, as `forget()` could not wipe it.
    fn all_of(
        &self,
        value: &[u8],
        open: impl FnOnce() -> Result<Arc<DataKeyHandle>>,
    ) -> Result<Vec<String>> {
        let forms = match &self.projection {
            Projection::Covering(projection) => projection.cover(value),
            Projection::Single(projection) => vec![projection.project(value)],
        };

        let info = [TAG_INFO, self.name.as_bytes()].concat();
        let tags = self.handle(open)?.use_key(|key| {
            let subkey = Zeroizing::new(hkdf_sha256(key, &info, b""));
            Ok(forms
                .iter()
                .map(|form| self.algorithm.tag(form.as_bytes(), subkey.as_slice()))
                .collect::<Vec<_>>())
        })?;

        tags.iter()
            .map(|tag| {
                if tag.len() != TAG_BYTES {
                    return Err(logic(format!(
                        "The blind index algorithm \"{}\" returned a {}-byte tag instead of {TAG_BYTES}.",
                        self.algorithm.class(),
                        tag.len()
                    )));
                }
                Ok(String::from_utf8_lossy(&bin2hex(tag)).into_owned())
            })
            .collect()
    }

    fn handle(
        &self,
        open: impl FnOnce() -> Result<Arc<DataKeyHandle>>,
    ) -> Result<Arc<DataKeyHandle>> {
        let kept = self
            .handle
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(handle) = kept.filter(|handle| !handle.is_released()) {
            return Ok(handle);
        }
        let handle = open()?;
        *self.handle.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::clone(&handle));
        Ok(handle)
    }
}

/// `final class BlindIndex`: an index over a wrapped data key, which the
/// KMS unwraps once.
#[derive(Debug)]
pub struct BlindIndex {
    kms: Arc<dyn DataKeyGeneratorInterface>,
    wrapped_key: Ciphertext,
    index: Index,
}

impl BlindIndex {
    /// `BlindIndex::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\BlindIndex";

    /// `new BlindIndex($kms, $wrappedKey, $name, $projection, $algorithm)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty name.
    pub fn new(
        kms: Arc<dyn DataKeyGeneratorInterface>,
        wrapped_key: Ciphertext,
        name: impl Into<PhpString>,
        projection: impl Into<Projection>,
        algorithm: Option<Arc<dyn AlgorithmInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            kms,
            wrapped_key,
            index: Index::new(name.into(), projection.into(), algorithm)?,
        })
    }

    fn open(&self) -> Result<Arc<DataKeyHandle>> {
        let data_key = self.kms.unwrap_data_key(&self.wrapped_key, b"")?;
        Ok(Arc::new(DataKeyHandle::new("blind-index", &data_key)?))
    }
}

impl BlindIndexInterface for BlindIndex {
    fn of(&self, value: &[u8]) -> Result<String> {
        self.index.of(Self::CLASS, value, || self.open())
    }

    fn all_of(&self, value: &[u8]) -> Result<Vec<String>> {
        self.index.all_of(value, || self.open())
    }
}

/// `final class StoredKeyBlindIndex`: an index over a data key of a store,
/// which opens it once for all its users.
///
/// It has a reference and not a scope, as the store can give a scope a new
/// key, and no tag that was written before would match.
#[derive(Debug)]
pub struct StoredKeyBlindIndex {
    store: Arc<dyn DataKeyStoreInterface>,
    reference: PhpString,
    index: Index,
}

impl StoredKeyBlindIndex {
    /// `StoredKeyBlindIndex::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\StoredKeyBlindIndex";

    /// `new StoredKeyBlindIndex($store, $reference, $name, $projection,
    /// $algorithm)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty name.
    pub fn new(
        store: Arc<dyn DataKeyStoreInterface>,
        reference: impl Into<PhpString>,
        name: impl Into<PhpString>,
        projection: impl Into<Projection>,
        algorithm: Option<Arc<dyn AlgorithmInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            store,
            reference: reference.into(),
            index: Index::new(name.into(), projection.into(), algorithm)?,
        })
    }
}

impl BlindIndexInterface for StoredKeyBlindIndex {
    fn of(&self, value: &[u8]) -> Result<String> {
        self.index.of(Self::CLASS, value, || {
            self.store.get(self.reference.as_bytes())
        })
    }

    fn all_of(&self, value: &[u8]) -> Result<Vec<String>> {
        self.index
            .all_of(value, || self.store.get(self.reference.as_bytes()))
    }
}
