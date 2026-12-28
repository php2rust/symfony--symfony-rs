//! Port of
//! Symfony\Component\ObjectMapper\Metadata\ReverseClassObjectMapperMetadataFactory.php:
//! adds the mappings a class map gives (source class to target classes),
//! read from the `#[Map]` attributes of the target classes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Metadata/ReverseClassObjectMapperMetadataFactory.php

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, Value};

use crate::class_hierarchy::get_all_properties;
use crate::exception::Result;
use crate::metadata::reflection_object_mapper_metadata_factory::{DOCTRINE_PROXY, map_attributes};
use crate::metadata::{Mapping, ObjectMapperMetadataFactoryInterface};
use crate::php;

/// `final class ReverseClassObjectMapperMetadataFactory`.
pub struct ReverseClassObjectMapperMetadataFactory {
    object_mapper_metadata_factory: Arc<dyn ObjectMapperMetadataFactoryInterface>,
    /// Source class to target classes.
    class_map: Vec<(String, Vec<String>)>,
    attributes_cache: Mutex<HashMap<String, Vec<Mapping>>>,
}

impl ReverseClassObjectMapperMetadataFactory {
    /// `new ReverseClassObjectMapperMetadataFactory($factory, $classMap)`.
    pub fn new(
        object_mapper_metadata_factory: Arc<dyn ObjectMapperMetadataFactoryInterface>,
        class_map: Vec<(String, Vec<String>)>,
    ) -> Self {
        Self {
            object_mapper_metadata_factory,
            class_map,
            attributes_cache: Mutex::new(HashMap::new()),
        }
    }

    /// The class map.
    pub fn class_map(&self) -> &[(String, Vec<String>)] {
        &self.class_map
    }

    /// Adds the mappings that the properties of the target classes declare
    /// for the source property `property`.
    fn add_property_mappings(
        &self,
        mappings: &mut Vec<Mapping>,
        object: &Object,
        property: &str,
        target_classes: &[String],
    ) -> Result<()> {
        let has_source_mappings = !mappings.is_empty();
        // skip the target's mapping of a target property that the
        // source already maps, unless the source's mapping depends
        // on a condition
        let source_mapped_targets: HashSet<String> = mappings
            .iter()
            .filter(|m| !m.if_.is_truthy())
            .map(|m| m.target.as_deref().unwrap_or(property).to_owned())
            .collect();
        let source_class_mappings =
            self.object_mapper_metadata_factory
                .create(object, None, &PhpArray::new())?;
        for target_class in target_classes {
            let source_declares_target = source_class_mappings
                .iter()
                .any(|m| m.target.as_deref() == Some(target_class.as_str()));
            let refl = reflection_class(target_class)?;
            for refl_property in get_all_properties(&refl) {
                let name = refl_property.name.as_str();
                for map in map_attributes(&php::property_attributes(&refl_property))? {
                    let applies = match map.source.as_deref() {
                        None => {
                            !has_source_mappings
                                && !source_declares_target
                                && name == property
                                && map.target.as_deref().unwrap_or(property) == property
                        }
                        Some(source) => {
                            !source_mapped_targets.contains(name)
                                && source.split(['.', '[', '?']).next() == Some(property)
                        }
                    };
                    if !applies {
                        continue;
                    }
                    mappings.push(Mapping::new(
                        Some(name),
                        Some(map.source.as_deref().unwrap_or(property)),
                        map.if_,
                        map.transform,
                        Some(target_class),
                    ));
                }
            }
        }
        Ok(())
    }
}

fn reflection_class(
    name: &str,
) -> Result<php2rs_compatibility_tools::value::reflection::ClassInfo> {
    php::class_info(name).ok_or_else(|| {
        Thrown::new(
            "ReflectionException",
            format!("Class \"{name}\" does not exist"),
            -1,
        )
        .into()
    })
}

impl ObjectMapperMetadataFactoryInterface for ReverseClassObjectMapperMetadataFactory {
    fn create(
        &self,
        object: &Object,
        property: Option<&str>,
        context: &PhpArray,
    ) -> Result<Vec<Mapping>> {
        let class = object.class();
        let property = property.filter(|p| !p.is_empty());
        let key = match property {
            Some(property) => format!("{class}.{property}"),
            None => class.to_owned(),
        };
        if let Some(cached) = self
            .attributes_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
        {
            return Ok(cached.clone());
        }
        let mut mappings = self
            .object_mapper_metadata_factory
            .create(object, property, context)?;
        let targets_of = |class: &str| {
            self.class_map
                .iter()
                .find(|(source, _)| source == class)
                .map(|(_, targets)| targets.clone())
        };
        let target_classes = targets_of(class)
            .or_else(|| {
                if !php::instance_of(object, DOCTRINE_PROXY) {
                    return None;
                }
                targets_of(php::object_info(object).parent()?)
            })
            .unwrap_or_default();
        if target_classes.is_empty() {
            return Ok(mappings);
        }
        match property {
            None => {
                for target_class in &target_classes {
                    if mappings
                        .iter()
                        .any(|m| m.target.as_deref() == Some(target_class.as_str()))
                    {
                        continue;
                    }
                    let mut matched = false;
                    let refl = reflection_class(target_class)?;
                    for map in map_attributes(&php::class_attributes(&refl.name))? {
                        if map
                            .source
                            .as_deref()
                            .is_some_and(|s| !s.is_empty() && php::is_a(class, s))
                        {
                            matched = true;
                            mappings.push(Mapping::new(
                                Some(target_class),
                                None,
                                map.if_,
                                map.transform,
                                Some(target_class),
                            ));
                        }
                    }
                    if !matched {
                        mappings.push(Mapping {
                            target_class: Some(target_class.clone()),
                            ..Mapping::target(target_class)
                        });
                    }
                }
            }
            Some(property) => {
                self.add_property_mappings(&mut mappings, object, property, &target_classes)?;
            }
        }
        self.attributes_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, mappings.clone());
        Ok(mappings)
    }
}

/// `$this->classMap[$class]` as PHP's `(array)` cast reads a class map
/// value: one class name or a list of them.
pub fn class_map_from_value(value: &Value) -> Vec<(String, Vec<String>)> {
    let Value::Array(map) = value else {
        return Vec::new();
    };
    map.iter()
        .map(|(source, targets)| {
            let source = String::from_utf8_lossy(&source.bytes()).into_owned();
            let targets = match targets {
                Value::Array(list) => list
                    .values()
                    .filter_map(|v| v.to_php_string().map(|s| s.to_string_lossy().into_owned()))
                    .collect(),
                other => other
                    .to_php_string()
                    .map(|s| s.to_string_lossy().into_owned())
                    .into_iter()
                    .collect(),
            };
            (source, targets)
        })
        .collect()
}
