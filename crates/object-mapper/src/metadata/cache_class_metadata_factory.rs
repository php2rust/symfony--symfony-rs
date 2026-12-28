//! Port of
//! Symfony\Component\ObjectMapper\Metadata\CacheClassMetadataFactory.php:
//! keeps the class metadata of a source and target pair in a PSR-6 pool.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Metadata/CacheClassMetadataFactory.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::Object;

use crate::exception::Result;
use crate::metadata::cache_key::encode_class;
use crate::metadata::metadata_values::MetadataPool;
use crate::metadata::{ClassMetadata, ClassMetadataFactoryInterface};

/// `final class CacheClassMetadataFactory`.
pub struct CacheClassMetadataFactory {
    decorated: Arc<dyn ClassMetadataFactoryInterface>,
    cache_item_pool: Arc<dyn MetadataPool>,
    loaded: Mutex<HashMap<(String, String), Arc<ClassMetadata>>>,
}

impl CacheClassMetadataFactory {
    /// `new CacheClassMetadataFactory($decorated, $cacheItemPool)`.
    pub fn new(
        decorated: Arc<dyn ClassMetadataFactoryInterface>,
        cache_item_pool: Arc<dyn MetadataPool>,
    ) -> Self {
        Self {
            decorated,
            cache_item_pool,
            loaded: Mutex::default(),
        }
    }

    fn load(&self, source: &Object, target: &Object) -> Result<Arc<ClassMetadata>> {
        let key = format!(
            "class_metadata__{}__{}",
            encode_class(source.class()),
            encode_class(target.class())
        );
        let hit = self.cache_item_pool.fetch(&key)?;
        if let Some(metadata) = hit.as_ref().and_then(ClassMetadata::from_value) {
            return Ok(Arc::new(metadata));
        }
        let metadata = self.decorated.create(source, target)?;
        self.cache_item_pool.store(&key, metadata.to_value())?;
        Ok(metadata)
    }
}

impl ClassMetadataFactoryInterface for CacheClassMetadataFactory {
    fn create(&self, source: &Object, target: &Object) -> Result<Arc<ClassMetadata>> {
        let key = (source.class().to_owned(), target.class().to_owned());
        let loaded = self
            .loaded
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .cloned();
        if let Some(metadata) = loaded {
            return Ok(metadata);
        }
        let metadata = self.load(source, target)?;
        self.loaded
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, Arc::clone(&metadata));
        Ok(metadata)
    }
}
