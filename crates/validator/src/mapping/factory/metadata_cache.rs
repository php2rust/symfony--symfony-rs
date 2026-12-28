//! The PSR-6 cache of [`LazyLoadingMetadataFactory`]: the pool it keeps
//! class metadata in, and the object it stores.
//!
//! PHP passes any `CacheItemPoolInterface` and stores the `ClassMetadata`
//! object in it. Here [`MetadataCache`] is a trait object over any
//! psr-cache pool, and the stored value is a [`ClassMetadataObject`]: a
//! PHP object of class `ClassMetadata` whose properties are those of
//! upstream's `__serialize()` (so a pool that serializes it writes PHP's
//! bytes) and whose deep copy (`ArrayAdapter`'s) is
//! `unserialize(serialize($metadata))`. A pool that gives back the
//! unserialized object (a generic object of that class) is read as
//! upstream's `__unserialize()` reads it.
//!
//! Upstream: none
//!
//! [`LazyLoadingMetadataFactory`]: crate::mapping::factory::lazy_loading_metadata_factory::LazyLoadingMetadataFactory

use std::sync::Arc;

use php2rs_compatibility_tools::value::deep_clone::{DeepCloner, NotInstantiable};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};

use crate::exception::Error;
use crate::mapping::class_metadata::ClassMetadata;
use crate::mapping::serialization::{
    CLASS_METADATA, class_metadata_of, class_metadata_properties, copy_class_metadata,
};

/// A cache pool as the factory uses it: `getItem()`, `isHit()`, `get()`,
/// `set()` and `save()`.
pub trait MetadataCache: Send + Sync {
    /// The value stored under `key`, `None` on a miss.
    ///
    /// # Errors
    ///
    /// What the pool throws (an invalid key).
    fn fetch(&self, key: &[u8]) -> Result<Option<Value>, Error>;

    /// Stores `value` under `key`: whether the pool saved it.
    ///
    /// # Errors
    ///
    /// What the pool throws (an invalid key).
    fn store(&self, key: &[u8], value: Value) -> Result<bool, Error>;
}

fn pool_error(error: &psr_cache::Throwable) -> Error {
    Error::php(Thrown::new(
        "Psr\\Cache\\InvalidArgumentException",
        error.to_string(),
        0,
    ))
}

impl<P: CacheItemPoolInterface + 'static> MetadataCache for P {
    fn fetch(&self, key: &[u8]) -> Result<Option<Value>, Error> {
        let item = self.get_item(key).map_err(|e| pool_error(&e))?;
        Ok(item.is_hit().then(|| item.get()))
    }

    fn store(&self, key: &[u8], value: Value) -> Result<bool, Error> {
        let mut item = self.get_item(key).map_err(|e| pool_error(&e))?;
        item.set(value);
        Ok(self.save(&item))
    }
}

/// `escapeClassName()`: the cache key of a class.
pub fn escape_class_name(class: &str) -> String {
    if class.contains('@') {
        // anonymous class: replace all PSR6-reserved characters
        return class
            .chars()
            .map(|c| match c {
                '\0' | '\\' | '/' | '@' | ':' | '{' | '}' | '(' | ')' => '.',
                other => other,
            })
            .collect();
    }
    class.replace('\\', ".")
}

/// A `ClassMetadata` as the PHP object a pool holds.
#[derive(Debug, Clone)]
pub struct ClassMetadataObject(pub ClassMetadata);

impl ClassMetadataObject {
    /// The metadata as a PHP value.
    pub fn value(metadata: ClassMetadata) -> Value {
        Value::new_object(Self(metadata))
    }

    /// The metadata a pool gave back: this object, or the object
    /// `unserialize()` made of one.
    ///
    /// # Errors
    ///
    /// A value that is not class metadata, and what the constructor of one
    /// of its constraints throws.
    pub fn metadata_of(value: &Value) -> Result<ClassMetadata, Error> {
        if let Value::Object(object) = value
            && let Some(object) = object.downcast_ref::<Self>()
        {
            return Ok(object.0.clone());
        }
        class_metadata_of(value)
    }
}

impl PhpObject for ClassMetadataObject {
    fn class(&self) -> &str {
        CLASS_METADATA
    }

    /// The properties of upstream's `__serialize()`; none when a
    /// constraint holds a closure, which PHP cannot serialize either.
    fn properties(&self) -> PhpArray {
        class_metadata_properties(&self.0).unwrap_or_default()
    }

    fn deep_clone(&self, cloner: &mut DeepCloner) -> Result<Object, NotInstantiable> {
        let _ = cloner;
        let copy = copy_class_metadata(&self.0).map_err(|_| NotInstantiable::of_type("Closure"))?;
        Ok(Arc::new(Self(copy)))
    }
}
