//! Port of Symfony\Component\Validator\Mapping\Factory\SharedMetadataFactory.php:
//! keeps the metadata that the decorated factory returns in memory for all
//! the instances created with the same key.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/Factory/SharedMetadataFactory.php

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Value, request_objects};

use crate::exception::Error;
use crate::mapping::MetadataRef;
use crate::mapping::factory::MetadataFactoryInterface;

/// `$loaded`: the metadata of each class, by the key of the factories.
static LOADED: LazyLock<Mutex<HashMap<String, HashMap<String, MetadataRef>>>> =
    LazyLock::new(Mutex::default);

/// `SharedMetadataFactory`.
pub struct SharedMetadataFactory {
    decorated: Arc<dyn MetadataFactoryInterface>,
    key: String,
}

impl std::fmt::Debug for SharedMetadataFactory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SharedMetadataFactory")
            .field("key", &self.key)
            .finish_non_exhaustive()
    }
}

impl SharedMetadataFactory {
    /// `new SharedMetadataFactory($decorated, $key)`.
    pub fn new(decorated: Arc<dyn MetadataFactoryInterface>, key: impl Into<String>) -> Self {
        Self {
            decorated,
            key: key.into(),
        }
    }

    fn loaded(&self, class: &str) -> Option<MetadataRef> {
        LOADED
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&self.key)?
            .get(class)
            .cloned()
    }
}

impl MetadataFactoryInterface for SharedMetadataFactory {
    fn get_metadata_for(&self, value: &Value) -> Result<MetadataRef, Error> {
        let class = match value {
            Value::Object(object) => object.class().to_owned(),
            Value::String(name) => name.to_string_lossy().trim_start_matches('\\').to_owned(),
            _ => return self.decorated.get_metadata_for(value),
        };
        if let Some(metadata) = self.loaded(&class) {
            return Ok(metadata);
        }
        // Loading a class loads its parents: the lock is not held meanwhile
        let metadata = request_objects::permanent(|| self.decorated.get_metadata_for(value))?;
        Ok(LOADED
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(self.key.clone())
            .or_default()
            .entry(class)
            .or_insert(metadata)
            .clone())
    }

    fn has_metadata_for(&self, value: &Value) -> bool {
        self.decorated.has_metadata_for(value)
    }
}
