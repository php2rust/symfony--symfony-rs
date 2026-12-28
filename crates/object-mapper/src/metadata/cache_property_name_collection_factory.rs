//! Port of
//! Symfony\Component\ObjectMapper\Metadata\CachePropertyNameCollectionFactory.php:
//! keeps the property names of a class in a PSR-6 pool.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Metadata/CachePropertyNameCollectionFactory.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Object, Value};

use crate::exception::Result;
use crate::metadata::PropertyNameCollectionFactoryInterface;
use crate::metadata::cache_key::encode_class;
use crate::metadata::metadata_values::{MetadataPool, list};

/// `final class CachePropertyNameCollectionFactory`.
pub struct CachePropertyNameCollectionFactory {
    decorated: Arc<dyn PropertyNameCollectionFactoryInterface>,
    cache_item_pool: Arc<dyn MetadataPool>,
    loaded: Mutex<HashMap<String, Arc<Vec<String>>>>,
}

fn names_of(value: &Value) -> Option<Arc<Vec<String>>> {
    let names = value
        .as_array()?
        .values()
        .map(|name| Some(name.to_php_string()?.to_string_lossy().into_owned()))
        .collect::<Option<_>>()?;
    Some(Arc::new(names))
}

impl CachePropertyNameCollectionFactory {
    /// `new CachePropertyNameCollectionFactory($decorated,
    /// $cacheItemPool)`.
    pub fn new(
        decorated: Arc<dyn PropertyNameCollectionFactoryInterface>,
        cache_item_pool: Arc<dyn MetadataPool>,
    ) -> Self {
        Self {
            decorated,
            cache_item_pool,
            loaded: Mutex::default(),
        }
    }

    fn load(&self, object: &Object) -> Result<Arc<Vec<String>>> {
        let key = format!("property_names__{}", encode_class(object.class()));
        let hit = self.cache_item_pool.fetch(&key)?;
        if let Some(names) = hit.as_ref().and_then(names_of) {
            return Ok(names);
        }
        let names = self.decorated.create(object)?;
        self.cache_item_pool
            .store(&key, list(&names, |name| Value::string(name.as_str())))?;
        Ok(names)
    }
}

impl PropertyNameCollectionFactoryInterface for CachePropertyNameCollectionFactory {
    fn create(&self, object: &Object) -> Result<Arc<Vec<String>>> {
        let loaded = self
            .loaded
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(object.class())
            .cloned();
        if let Some(names) = loaded {
            return Ok(names);
        }
        let names = self.load(object)?;
        self.loaded
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(object.class().to_owned(), Arc::clone(&names));
        Ok(names)
    }
}
