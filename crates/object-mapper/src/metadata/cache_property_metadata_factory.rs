//! Port of
//! Symfony\Component\ObjectMapper\Metadata\CachePropertyMetadataFactory.php:
//! keeps the property metadata of a source and target pair in a PSR-6
//! pool, as a single item covering every property that either class
//! declares.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Metadata/CachePropertyMetadataFactory.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};

use crate::exception::Result;
use crate::metadata::cache_key::encode_class;
use crate::metadata::metadata_values::MetadataPool;
use crate::metadata::{
    PropertyMetadata, PropertyMetadataFactoryInterface, PropertyNameCollectionFactoryInterface,
};

/// The metadata of the properties of a pair by name.
type PairMetadata = HashMap<String, Arc<PropertyMetadata>>;

/// `final class CachePropertyMetadataFactory`.
pub struct CachePropertyMetadataFactory {
    decorated: Arc<dyn PropertyMetadataFactoryInterface>,
    cache_item_pool: Arc<dyn MetadataPool>,
    property_name_collection_factory: Arc<dyn PropertyNameCollectionFactoryInterface>,
    loaded: Mutex<HashMap<(String, String), PairMetadata>>,
}

fn pair_of(value: &Value) -> Option<PairMetadata> {
    value
        .as_array()?
        .iter()
        .map(|(name, metadata)| {
            let name = String::from_utf8_lossy(&name.bytes()).into_owned();
            Some((name, Arc::new(PropertyMetadata::from_value(metadata)?)))
        })
        .collect()
}

impl CachePropertyMetadataFactory {
    /// `new CachePropertyMetadataFactory($decorated, $cacheItemPool,
    /// $propertyNameCollectionFactory)`.
    pub fn new(
        decorated: Arc<dyn PropertyMetadataFactoryInterface>,
        cache_item_pool: Arc<dyn MetadataPool>,
        property_name_collection_factory: Arc<dyn PropertyNameCollectionFactoryInterface>,
    ) -> Self {
        Self {
            decorated,
            cache_item_pool,
            property_name_collection_factory,
            loaded: Mutex::default(),
        }
    }

    fn load(&self, source: &Object, target: &Object) -> Result<PairMetadata> {
        let key = format!(
            "property_metadata__{}__{}",
            encode_class(source.class()),
            encode_class(target.class())
        );
        let hit = self.cache_item_pool.fetch(&key)?;
        if let Some(pair) = hit.as_ref().and_then(pair_of) {
            return Ok(pair);
        }
        let mut pair = PairMetadata::new();
        let mut values = PhpArray::new();
        for object in [source, target] {
            for name in self.property_name_collection_factory.create(object)?.iter() {
                if pair.contains_key(name) {
                    continue;
                }
                let metadata = self.decorated.create(source, target, name)?;
                values.insert(name.as_str(), metadata.to_value());
                pair.insert(name.clone(), metadata);
            }
        }
        self.cache_item_pool.store(&key, Value::Array(values))?;
        Ok(pair)
    }
}

impl PropertyMetadataFactoryInterface for CachePropertyMetadataFactory {
    fn create(
        &self,
        source: &Object,
        target: &Object,
        property: &str,
    ) -> Result<Arc<PropertyMetadata>> {
        let key = (source.class().to_owned(), target.class().to_owned());
        let lock = || self.loaded.lock().unwrap_or_else(PoisonError::into_inner);
        let is_loaded = lock().contains_key(&key);
        if !is_loaded {
            let pair = self.load(source, target)?;
            lock().insert(key.clone(), pair);
        }
        let known = lock()
            .get(&key)
            .and_then(|pair| pair.get(property).cloned());
        if let Some(metadata) = known {
            return Ok(metadata);
        }
        let metadata = self.decorated.create(source, target, property)?;
        lock()
            .entry(key)
            .or_default()
            .insert(property.to_owned(), Arc::clone(&metadata));
        Ok(metadata)
    }
}
