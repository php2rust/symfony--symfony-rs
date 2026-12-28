//! Port of
//! Symfony\Component\ObjectMapper\Metadata\SharedClassMetadataFactory.php:
//! shares the class metadata between the factories with the same key, for
//! the life of the process.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Metadata/SharedClassMetadataFactory.php

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use php2rs_compatibility_tools::value::Object;

use crate::exception::Result;
use crate::metadata::{ClassMetadata, ClassMetadataFactoryInterface};

/// `self::$loaded`: by the key of the factory, then by class.
static LOADED: LazyLock<Mutex<HashMap<[String; 3], Arc<ClassMetadata>>>> =
    LazyLock::new(Mutex::default);

/// `final class SharedClassMetadataFactory`.
pub struct SharedClassMetadataFactory {
    decorated: Arc<dyn ClassMetadataFactoryInterface>,
    key: String,
}

impl SharedClassMetadataFactory {
    /// `new SharedClassMetadataFactory($decorated, $key)`.
    pub fn new(decorated: Arc<dyn ClassMetadataFactoryInterface>, key: impl Into<String>) -> Self {
        Self {
            decorated,
            key: key.into(),
        }
    }
}

impl ClassMetadataFactoryInterface for SharedClassMetadataFactory {
    fn create(&self, source: &Object, target: &Object) -> Result<Arc<ClassMetadata>> {
        let key = [self.key.as_str(), source.class(), target.class()].map(str::to_owned);
        let loaded = LOADED
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .cloned();
        if let Some(metadata) = loaded {
            return Ok(metadata);
        }
        let metadata = self.decorated.create(source, target)?;
        LOADED
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, Arc::clone(&metadata));
        Ok(metadata)
    }
}
