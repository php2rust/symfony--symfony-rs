//! Port of
//! Symfony\Component\ObjectMapper\Metadata\SharedPropertyNameCollectionFactory.php:
//! shares the property names between the factories with the same key, for
//! the life of the process.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Metadata/SharedPropertyNameCollectionFactory.php

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use php2rs_compatibility_tools::value::Object;

use crate::exception::Result;
use crate::metadata::PropertyNameCollectionFactoryInterface;

type PropertyNames = HashMap<[String; 2], Arc<Vec<String>>>;

/// `self::$loaded`: by the key of the factory, then by class.
static LOADED: LazyLock<Mutex<PropertyNames>> = LazyLock::new(Mutex::default);

/// `final class SharedPropertyNameCollectionFactory`.
pub struct SharedPropertyNameCollectionFactory {
    decorated: Arc<dyn PropertyNameCollectionFactoryInterface>,
    key: String,
}

impl SharedPropertyNameCollectionFactory {
    /// `new SharedPropertyNameCollectionFactory($decorated, $key)`.
    pub fn new(
        decorated: Arc<dyn PropertyNameCollectionFactoryInterface>,
        key: impl Into<String>,
    ) -> Self {
        Self {
            decorated,
            key: key.into(),
        }
    }
}

impl PropertyNameCollectionFactoryInterface for SharedPropertyNameCollectionFactory {
    fn create(&self, object: &Object) -> Result<Arc<Vec<String>>> {
        let key = [self.key.as_str(), object.class()].map(str::to_owned);
        let loaded = LOADED
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .cloned();
        if let Some(metadata) = loaded {
            return Ok(metadata);
        }
        let metadata = self.decorated.create(object)?;
        LOADED
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, Arc::clone(&metadata));
        Ok(metadata)
    }
}
