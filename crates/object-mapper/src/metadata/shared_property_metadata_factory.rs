//! Port of
//! Symfony\Component\ObjectMapper\Metadata\SharedPropertyMetadataFactory.php:
//! shares the property metadata between the factories with the same key,
//! for the life of the process.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Metadata/SharedPropertyMetadataFactory.php

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use php2rs_compatibility_tools::value::Object;

use crate::exception::Result;
use crate::metadata::{PropertyMetadata, PropertyMetadataFactoryInterface};

/// `self::$loaded`: by the key of the factory, then by class.
static LOADED: LazyLock<Mutex<HashMap<[String; 4], Arc<PropertyMetadata>>>> =
    LazyLock::new(Mutex::default);

/// `final class SharedPropertyMetadataFactory`.
pub struct SharedPropertyMetadataFactory {
    decorated: Arc<dyn PropertyMetadataFactoryInterface>,
    key: String,
}

impl SharedPropertyMetadataFactory {
    /// `new SharedPropertyMetadataFactory($decorated, $key)`.
    pub fn new(
        decorated: Arc<dyn PropertyMetadataFactoryInterface>,
        key: impl Into<String>,
    ) -> Self {
        Self {
            decorated,
            key: key.into(),
        }
    }
}

impl PropertyMetadataFactoryInterface for SharedPropertyMetadataFactory {
    fn create(
        &self,
        source: &Object,
        target: &Object,
        property: &str,
    ) -> Result<Arc<PropertyMetadata>> {
        let key = [self.key.as_str(), source.class(), target.class(), property].map(str::to_owned);
        let loaded = LOADED
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .cloned();
        if let Some(metadata) = loaded {
            return Ok(metadata);
        }
        let metadata = self.decorated.create(source, target, property)?;
        LOADED
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, Arc::clone(&metadata));
        Ok(metadata)
    }
}
