//! Port of
//! Symfony\Component\ObjectMapper\Metadata\PropertyTypeMappingMetadataFactory.php:
//! maps a nested object to the class typing the property it is written
//! into, based on the `#[Map]` attributes that class declares. It only
//! answers when the decorated factory reports no mapping for the object,
//! and only when the mapper describes the destination in the context.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Metadata/PropertyTypeMappingMetadataFactory.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::reflection::MethodInfo;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Value};

use crate::class_hierarchy::get_property_class;
use crate::exception::{Error, Result};
use crate::metadata::reflection_object_mapper_metadata_factory::map_attributes;
use crate::metadata::{Mapping, ObjectMapperMetadataFactoryInterface};
use crate::php;

/// `final class PropertyTypeMappingMetadataFactory`.
pub struct PropertyTypeMappingMetadataFactory {
    inner: Arc<dyn ObjectMapperMetadataFactoryInterface>,
    /// By target class, target property and class of the object.
    mappings_cache: Mutex<HashMap<[String; 3], Vec<Mapping>>>,
}

/// A class name or a property name of the context.
pub(crate) fn context_text(context: &PhpArray, key: &str) -> Option<String> {
    match context.get(&Key::from(key))? {
        Value::Null => None,
        value => value
            .to_php_string()
            .map(|text| text.to_string_lossy().into_owned()),
    }
}

impl PropertyTypeMappingMetadataFactory {
    /// `new PropertyTypeMappingMetadataFactory($inner)`.
    pub fn new(inner: Arc<dyn ObjectMapperMetadataFactoryInterface>) -> Self {
        Self {
            inner,
            mappings_cache: Mutex::default(),
        }
    }
}

/// `createFromPropertyType($object, $targetClass, $targetProperty)`.
fn create_from_property_type(
    object: &Object,
    target_class: &str,
    target_property: &str,
) -> Result<Vec<Mapping>> {
    let target_refl = php::class_info(target_class)
        .ok_or_else(|| Error::mapping(format!("Class \"{target_class}\" does not exist")))?;
    let Some(property_class) = get_property_class(&target_refl, target_property) else {
        return Ok(Vec::new());
    };
    if php::instance_of(object, &property_class) {
        return Ok(Vec::new());
    }
    let Some(refl) = php::class(&property_class) else {
        return Ok(Vec::new());
    };
    let is_instantiable = !refl.is_abstract
        && php::enum_cases(&property_class).is_none()
        && refl.info.constructor().is_none_or(MethodInfo::is_public);

    let mut mappings = Vec::new();
    for map in map_attributes(&php::class_attributes(&property_class))? {
        let applies = map
            .source
            .as_deref()
            .is_some_and(|source| !source.is_empty() && php::instance_of(object, source));
        if !applies {
            continue;
        }
        // a transform returns the value to store, so the mapper never
        // instantiates the class itself
        if !map.transform.is_truthy() && !is_instantiable {
            return Err(Error::mapping(format!(
                "Cannot infer a mapping target for \"{}\" from property \"{target_class}::${target_property}\": class \"{property_class}\" is not instantiable.",
                php::debug_type(object)
            )));
        }
        mappings.push(Mapping::new(
            Some(&property_class),
            None,
            map.if_,
            map.transform,
            None,
        ));
    }
    Ok(mappings)
}

impl ObjectMapperMetadataFactoryInterface for PropertyTypeMappingMetadataFactory {
    fn create(
        &self,
        object: &Object,
        property: Option<&str>,
        context: &PhpArray,
    ) -> Result<Vec<Mapping>> {
        let mappings = self.inner.create(object, property, context)?;
        if !mappings.is_empty() || property.is_some() {
            return Ok(mappings);
        }
        let (Some(target), Some(target_property)) = (
            context_text(context, "target"),
            context_text(context, "target_property"),
        ) else {
            return Ok(mappings);
        };
        let key = [target, target_property, object.class().to_owned()];
        let known = self
            .mappings_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .cloned();
        if let Some(mappings) = known {
            return Ok(mappings);
        }
        let mappings = create_from_property_type(object, &key[0], &key[1])?;
        self.mappings_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, mappings.clone());
        Ok(mappings)
    }
}
