//! Port of
//! Symfony\Component\ObjectMapper\Metadata\ReflectionObjectMapperMetadataFactory.php:
//! the mappings the `#[Map]` attributes of a class and its properties
//! give.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Metadata/ReflectionObjectMapperMetadataFactory.php

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use php_value::{Object, PhpArray};

use crate::attribute::{Map, map};
use crate::exception::Result;
use crate::metadata::{Mapping, ObjectMapperMetadataFactoryInterface};
use crate::php::{self, Attribute};

/// `Doctrine\Persistence\Proxy`: the class of a proxy extends the class it
/// stands for, which declares the attributes.
pub(crate) const DOCTRINE_PROXY: &str = "Doctrine\\Persistence\\Proxy";

/// `getAttributes(Map::class, \ReflectionAttribute::IS_INSTANCEOF)`, each
/// attribute instantiated.
pub(crate) fn map_attributes(attributes: &[Attribute]) -> Result<Vec<Map>> {
    attributes
        .iter()
        .filter(|a| php::is_a(&a.name, map::CLASS))
        .map(|a| Map::from_attribute(a).map_err(Into::into))
        .collect()
}

/// `final class ReflectionObjectMapperMetadataFactory`.
#[derive(Debug, Default)]
pub struct ReflectionObjectMapperMetadataFactory {
    /// By class and property (empty for the class itself).
    attributes_cache: Mutex<HashMap<(String, String), Vec<Mapping>>>,
}

impl ReflectionObjectMapperMetadataFactory {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ObjectMapperMetadataFactoryInterface for ReflectionObjectMapperMetadataFactory {
    fn create(
        &self,
        object: &Object,
        property: Option<&str>,
        _context: &PhpArray,
    ) -> Result<Vec<Mapping>> {
        let key = (
            object.class().to_owned(),
            property.unwrap_or_default().to_owned(),
        );
        if let Some(cached) = self
            .attributes_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
        {
            return Ok(cached.clone());
        }
        let refl = php::object_info(object);
        let attributes = match property.filter(|p| !p.is_empty()) {
            Some(property) => match get_property_from_hierarchy(&refl, property) {
                Some(property) => php::property_attributes(&property),
                None => Vec::new(),
            },
            None => php::class_attributes(&refl.name),
        };
        let mut maps = map_attributes(&attributes)?;
        if maps.is_empty()
            && property.is_none_or(str::is_empty)
            && php::instance_of(object, DOCTRINE_PROXY)
            && let Some(parent) = refl.parent()
        {
            maps = map_attributes(&php::class_attributes(parent))?;
        }
        let mappings: Vec<Mapping> = maps.into_iter().map(Mapping::from_map).collect();
        self.attributes_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, mappings.clone());
        Ok(mappings)
    }
}

/// `ClassHierarchyTrait::getAllProperties()`: the properties of the class
/// and its parents (a parent's private ones included), the nearest
/// declaration of each name first.
pub fn get_all_properties(
    refl: &php_value::reflection::ClassInfo,
) -> Vec<php_value::reflection::PropertyInfo> {
    let mut properties = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut current = Some(refl.clone());
    while let Some(info) = current {
        for property in php::properties(&info) {
            if seen.contains(&property.name) {
                continue;
            }
            seen.push(property.name.clone());
            properties.push(property);
        }
        current = php::parent_info(&info);
    }
    properties
}

/// `ClassHierarchyTrait::getPropertyFromHierarchy()`.
pub fn get_property_from_hierarchy(
    refl: &php_value::reflection::ClassInfo,
    name: &str,
) -> Option<php_value::reflection::PropertyInfo> {
    let mut current = Some(refl.clone());
    while let Some(info) = current {
        if let Some(property) = php::property(&info, name) {
            return Some(property);
        }
        current = php::parent_info(&info);
    }
    None
}
