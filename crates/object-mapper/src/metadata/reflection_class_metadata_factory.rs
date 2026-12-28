//! Port of
//! Symfony\Component\ObjectMapper\Metadata\ReflectionClassMetadataFactory.php:
//! the class metadata by reflection, kept for each source and target
//! class.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Metadata/ReflectionClassMetadataFactory.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::reflection::{MethodInfo, ParameterKind, PropertyInfo};
use php2rs_compatibility_tools::value::{Object, PhpArray};

use crate::class_hierarchy::get_all_properties;
use crate::exception::Result;
use crate::metadata::{
    ClassMetadata, ClassMetadataFactoryInterface, ConstructorParameterMetadata, Mapping,
    ObjectMapperMetadataFactoryInterface,
};
use crate::php;

/// `final class ReflectionClassMetadataFactory`.
pub struct ReflectionClassMetadataFactory {
    metadata_factory: Arc<dyn ObjectMapperMetadataFactoryInterface>,
    metadata: Mutex<HashMap<(String, String), Arc<ClassMetadata>>>,
}

impl ReflectionClassMetadataFactory {
    /// `new ReflectionClassMetadataFactory($metadataFactory)`.
    pub fn new(metadata_factory: Arc<dyn ObjectMapperMetadataFactoryInterface>) -> Self {
        Self {
            metadata_factory,
            metadata: Mutex::default(),
        }
    }

    fn mappings(&self, object: &Object, property: Option<&str>) -> Result<Vec<Mapping>> {
        self.metadata_factory
            .create(object, property, &PhpArray::new())
    }

    fn do_create(&self, source: &Object, target: &Object) -> Result<ClassMetadata> {
        let target_refl = php::object_info(target);
        let constructor = target_refl.constructor();
        let constructor_parameters = constructor
            .iter()
            .flat_map(|constructor| {
                constructor.parameters.iter().map(|parameter| {
                    let default = parameter
                        .default
                        .clone()
                        .filter(|_| parameter.kind == ParameterKind::Optional);
                    let metadata = ConstructorParameterMetadata {
                        has_default: default.is_some(),
                        default: default.unwrap_or_default(),
                        read_only: php::property(&target_refl, &parameter.name)
                            .is_some_and(|property| property.is_readonly()),
                        variadic: parameter.kind == ParameterKind::Variadic,
                        promoted: php::is_promoted(&constructor.class, &parameter.name),
                    };
                    (parameter.name.clone(), metadata)
                })
            })
            .collect();
        let class_mappings = filter_metadata_by_target_class(self.mappings(source, None)?, target);

        Ok(ClassMetadata {
            read_metadata_from_target: class_mappings.is_empty()
                && !self.source_carries_property_metadata(source, target)?,
            class_mappings_from_target: if class_mappings.is_empty() {
                filter_metadata_by_source(
                    filter_metadata_by_target_class(self.mappings(target, None)?, target),
                    source,
                )
            } else {
                Vec::new()
            },
            class_mappings,
            has_constructor: constructor.is_some(),
            constructor_parameters,
            required_constructor_parameters: constructor
                .map_or(0, MethodInfo::number_of_required_parameters),
            read_only_properties: php::properties(&target_refl)
                .into_iter()
                .filter(PropertyInfo::is_readonly)
                .map(|property| property.name)
                .collect(),
        })
    }

    fn source_carries_property_metadata(&self, source: &Object, target: &Object) -> Result<bool> {
        for property in get_all_properties(&php::object_info(source)) {
            let mappings = self.mappings(source, Some(&property.name))?;
            if !filter_metadata_by_target_class(mappings, target).is_empty() {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

impl ClassMetadataFactoryInterface for ReflectionClassMetadataFactory {
    fn create(&self, source: &Object, target: &Object) -> Result<Arc<ClassMetadata>> {
        let key = (source.class().to_owned(), target.class().to_owned());
        let known = self
            .metadata
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .cloned();
        if let Some(metadata) = known {
            return Ok(metadata);
        }
        let metadata = Arc::new(self.do_create(source, target)?);
        self.metadata
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, Arc::clone(&metadata));
        Ok(metadata)
    }
}

/// Removes the mappings that the metadata factory created for another
/// target class.
fn filter_metadata_by_target_class(mut metadata: Vec<Mapping>, target: &Object) -> Vec<Mapping> {
    metadata.retain(|mapping| {
        mapping
            .for_target_class()
            .is_none_or(|class| php::instance_of(target, class))
    });
    metadata
}

/// Narrows the class-level mappings of a target to the ones describing a
/// mapping from the given source: a mapping declaring a source class
/// applies when the source is an instance of it, one declaring only a
/// target describes the mapping from the target class to that target, and
/// one declaring neither applies to any source.
fn filter_metadata_by_source(mut metadata: Vec<Mapping>, source: &Object) -> Vec<Mapping> {
    metadata.retain(|mapping| match &mapping.source {
        Some(class) => php::instance_of(source, class),
        None => mapping.target.is_none(),
    });
    metadata
}
