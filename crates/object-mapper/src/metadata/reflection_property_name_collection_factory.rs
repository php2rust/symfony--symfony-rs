//! Port of
//! Symfony\Component\ObjectMapper\Metadata\ReflectionPropertyNameCollectionFactory.php:
//! the names of the non-static properties, by reflection.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Metadata/ReflectionPropertyNameCollectionFactory.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::Object;

use crate::class_hierarchy::get_all_properties;
use crate::exception::Result;
use crate::metadata::PropertyNameCollectionFactoryInterface;
use crate::php;

/// `final class ReflectionPropertyNameCollectionFactory`.
#[derive(Debug, Default)]
pub struct ReflectionPropertyNameCollectionFactory {
    collections: Mutex<HashMap<String, Arc<Vec<String>>>>,
}

impl ReflectionPropertyNameCollectionFactory {
    /// `new ReflectionPropertyNameCollectionFactory()`.
    pub fn new() -> Self {
        Self::default()
    }
}

impl PropertyNameCollectionFactoryInterface for ReflectionPropertyNameCollectionFactory {
    fn create(&self, object: &Object) -> Result<Arc<Vec<String>>> {
        let mut collections = self
            .collections
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(names) = collections.get(object.class()) {
            return Ok(Arc::clone(names));
        }
        let names: Arc<Vec<String>> = Arc::new(
            get_all_properties(&php::object_info(object))
                .into_iter()
                .filter(|property| !property.is_static())
                .map(|property| property.name)
                .collect(),
        );
        collections.insert(object.class().to_owned(), Arc::clone(&names));
        drop(collections);
        Ok(names)
    }
}
