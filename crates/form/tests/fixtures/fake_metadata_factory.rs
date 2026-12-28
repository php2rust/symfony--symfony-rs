//! Port of the validator's Tests/Fixtures/FakeMetadataFactory.php, which
//! the form tests use.
//!
//! Upstream: symfony/validator Tests/Fixtures/FakeMetadataFactory.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::Value;
use symfony_validator::Error;
use symfony_validator::exception::Class;
use symfony_validator::mapping::MetadataRef;
use symfony_validator::mapping::class_metadata::SharedClassMetadata;
use symfony_validator::mapping::factory::MetadataFactoryInterface;

/// `FakeMetadataFactory`: the metadata added with `addMetadata()`, by
/// class name.
#[derive(Debug, Default)]
pub struct FakeMetadataFactory {
    metadatas: Mutex<HashMap<String, MetadataRef>>,
}

impl FakeMetadataFactory {
    /// `addMetadata($metadata)`.
    pub fn add_metadata(&self, metadata: &Arc<SharedClassMetadata>) {
        let class = metadata.read().get_class_name().to_owned();
        self.metadatas
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(class, metadata.clone());
    }

    /// The metadata of `value`'s class, or the class name that has none.
    fn lookup(&self, value: &Value) -> Option<Result<MetadataRef, String>> {
        let class = match value {
            Value::Object(object) => object.class().to_owned(),
            Value::String(class) => class.to_string_lossy().into_owned(),
            _ => return None,
        };
        let metadatas = self
            .metadatas
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        Some(metadatas.get(&class).cloned().ok_or(class))
    }
}

impl MetadataFactoryInterface for FakeMetadataFactory {
    fn get_metadata_for(&self, value: &Value) -> Result<MetadataRef, Error> {
        match self.lookup(value) {
            None => Err(Error::new(
                Class::NoSuchMetadata,
                format!("No metadata for type \"{}\".", value.debug_type()),
            )),
            Some(Ok(metadata)) => Ok(metadata),
            Some(Err(class)) => Err(Error::new(
                Class::NoSuchMetadata,
                format!("No metadata for \"{class}\""),
            )),
        }
    }

    fn has_metadata_for(&self, value: &Value) -> bool {
        matches!(self.lookup(value), Some(Ok(_)))
    }
}
