//! Port of Symfony\Component\Cache\Adapter\ApcuAdapter.php: an
//! [`AbstractAdapter`] over `APCu` ([`crate::php_apcu`], the extension's
//! store in this process). `APCu` is always enabled here, on the command
//! line too (`apc.enable_cli=1`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/ApcuAdapter.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use psr_cache::Throwable;

use crate::abstract_adapter::{AbstractAdapter, Backend};
use crate::cache_item::CacheItem;
use crate::marshaller::{self, MarshallerInterface};
use crate::php_apcu;
use crate::value_wrapper::Packed;

/// `ApcuAdapter::class`.
pub const CLASS: &str = "Symfony\\Component\\Cache\\Adapter\\ApcuAdapter";

/// `ApcuAdapter`: an [`AbstractAdapter`] over `APCu`.
pub type ApcuAdapter = AbstractAdapter<Apcu>;

/// The storage of an [`ApcuAdapter`]: its optional marshaller.
#[derive(Clone)]
pub struct Apcu {
    marshaller: Option<Arc<dyn MarshallerInterface>>,
}

impl std::fmt::Debug for Apcu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Apcu")
            .field("marshaller", &self.marshaller.is_some())
            .finish()
    }
}

impl AbstractAdapter<Apcu> {
    /// `new ApcuAdapter($namespace, $defaultLifetime, $version,
    /// $marshaller)`: with a version, the version is the last part of the
    /// namespace, and the items of every version are cleared when nothing
    /// is stored for this one (`$version.'@'.$namespace`).
    ///
    /// # Errors
    ///
    /// Upstream's `InvalidArgumentException` for a namespace with a
    /// character other than `[-+_.A-Za-z0-9]` or an invalid version.
    pub fn create(
        namespace: &[u8],
        default_lifetime: i64,
        version: Option<&[u8]>,
        marshaller: Option<Arc<dyn MarshallerInterface>>,
    ) -> Result<Self, Throwable> {
        let mut versioned = namespace.to_vec();
        if let Some(version) = version {
            CacheItem::validate_key_bytes(version)?;
            if !namespace.is_empty() {
                versioned.push(Apcu::NS_SEPARATOR);
            }
            let key = [version, b"@", namespace].concat();
            if !php_apcu::exists(&key) {
                Apcu::clear(&versioned);
                php_apcu::add(&key, &Value::Null)?;
            }

            // Versions that are used at the same time or again after a rollback must not share their entries
            versioned.extend_from_slice(version);
        }
        Self::new(Apcu { marshaller }, &versioned, default_lifetime)
    }

    /// `ApcuAdapter::isSupported()`.
    pub const fn is_supported() -> bool {
        true
    }
}

impl Apcu {
    /// `doClear($namespace)`.
    fn clear(namespace: &[u8]) -> bool {
        if namespace.is_empty() {
            php_apcu::clear_cache()
        } else {
            php_apcu::delete_prefixed(namespace)
        }
    }
}

impl Backend for Apcu {
    const CLASS: &'static str = CLASS;

    fn do_fetch(&self, ids: &[Vec<u8>]) -> Result<Vec<(Vec<u8>, Packed)>, Throwable> {
        let mut values = Vec::new();
        for (id, value) in php_apcu::fetch(ids)? {
            let value = match &self.marshaller {
                Some(marshaller) => {
                    marshaller.unmarshall(value.to_php_string().unwrap_or_default().as_bytes())?
                }
                None => value,
            };
            if let Some(packed) = marshaller::unpack(value) {
                values.push((id, packed));
            }
        }
        Ok(values)
    }

    fn do_have(&self, id: &[u8]) -> Result<bool, Throwable> {
        Ok(php_apcu::exists(id))
    }

    fn do_clear(&self, namespace: &[u8]) -> Result<bool, Throwable> {
        Ok(Self::clear(namespace))
    }

    fn do_delete(&self, ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        for id in ids {
            php_apcu::delete(id);
        }
        Ok(true)
    }

    fn do_save(&self, values: &[(Vec<u8>, Packed)], lifetime: i64) -> Result<bool, Throwable> {
        let values: Vec<(Vec<u8>, Value)> = values
            .iter()
            .map(|(id, packed)| (id.clone(), marshaller::pack(packed)))
            .collect();
        let (values, failed) = match &self.marshaller {
            Some(marshaller) => {
                let (values, failed) = marshaller.marshall(&values)?;
                if values.is_empty() {
                    return Ok(failed.is_empty());
                }
                let values = values
                    .into_iter()
                    .map(|(id, data)| (id, Value::String(data)))
                    .collect();
                (values, failed)
            }
            None => (values, Vec::new()),
        };
        let not_stored = php_apcu::store_values(&values, lifetime)?;
        Ok(failed.is_empty() && not_stored.is_empty())
    }

    fn duplicate(&self) -> Self {
        self.clone()
    }
}
