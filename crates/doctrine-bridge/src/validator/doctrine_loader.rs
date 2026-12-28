//! Port of Symfony\Bridge\Doctrine\Validator\DoctrineLoader: guesses and
//! loads the appropriate constraints using Doctrine's metadata.
//!
//! Setting the max of an existing `Length` constraint replaces it with a
//! copy that has the max (`ClassMetadata::replace_constraint()`): shared
//! constraints are immutable here.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Validator/DoctrineLoader.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::reflection::Visibility;
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use symfony_validator::constraints::length::{Length, LengthOptions};
use symfony_validator::constraints::valid::Valid;
use symfony_validator::mapping::MetadataInterface as _;
use symfony_validator::mapping::class_metadata::ClassMetadata;
use symfony_validator::mapping::generic_metadata::AutoMappingStrategy;
use symfony_validator::mapping::loader::LoaderInterface;
use symfony_validator::mapping::loader::property_info_loader::is_auto_mapping_enabled_for_class;
use symfony_validator::mapping::member_metadata::{class_info, property_exists};
use symfony_validator::{ConstraintRef, Error};

use super::constraints::unique_entity::UniqueEntity;

/// The classes of the mapping exceptions `loadClassMetadata()` catches.
const MAPPING_EXCEPTIONS: [&str; 2] = [
    "Doctrine\\Persistence\\Mapping\\MappingException",
    "Doctrine\\ORM\\Mapping\\MappingException",
];

/// `final class DoctrineLoader implements LoaderInterface`.
pub struct DoctrineLoader {
    entity_manager: Arc<dyn EntityManagerInterface>,
    class_validator_regexp: Option<String>,
}

impl fmt::Debug for DoctrineLoader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DoctrineLoader")
            .field("class_validator_regexp", &self.class_validator_regexp)
            .finish_non_exhaustive()
    }
}

impl DoctrineLoader {
    /// `DoctrineLoader::class`.
    pub const CLASS: &'static str = "Symfony\\Bridge\\Doctrine\\Validator\\DoctrineLoader";

    /// `new DoctrineLoader($entityManager, $classValidatorRegexp)`.
    pub fn new(
        entity_manager: Arc<dyn EntityManagerInterface>,
        class_validator_regexp: Option<String>,
    ) -> Self {
        Self {
            entity_manager,
            class_validator_regexp,
        }
    }
}

/// `$constraint` as a `T`, when it is one.
fn downcast<T: 'static>(constraint: &ConstraintRef) -> Option<&T> {
    (constraint.as_ref() as &dyn std::any::Any).downcast_ref::<T>()
}

/// `getExistingUniqueFields($metadata)`.
fn get_existing_unique_fields(metadata: &ClassMetadata) -> Vec<String> {
    let mut fields = Vec::new();
    for constraint in metadata.get_constraints() {
        let Some(unique_entity) = downcast::<UniqueEntity>(&constraint) else {
            continue;
        };

        match &unique_entity.fields {
            Value::String(field) => fields.push(field.to_string_lossy().into_owned()),
            Value::Array(array) if array.len() == 1 => {
                if let Some(field) = array.get(&0.into()).and_then(Value::to_php_string) {
                    fields.push(field.to_string_lossy().into_owned());
                }
            }
            _ => {}
        }
    }

    fields
}

impl LoaderInterface for DoctrineLoader {
    fn load_class_metadata(&self, metadata: &mut ClassMetadata) -> Result<bool, Error> {
        let class_name = metadata.get_class_name().to_owned();
        let doctrine_metadata = match self.entity_manager.get_class_metadata(&class_name) {
            Ok(doctrine_metadata) => doctrine_metadata,
            Err(e) if MAPPING_EXCEPTIONS.contains(&e.class.as_str()) => return Ok(false),
            Err(e) => return Err(Error::php(e)),
        };
        let doctrine_metadata = doctrine_metadata.read();

        let mut loaded = false;
        let enabled_for_class =
            is_auto_mapping_enabled_for_class(metadata, self.class_validator_regexp.as_deref())?;

        let existing_unique_fields = get_existing_unique_fields(metadata);

        // Type and nullable aren't handled here, use the PropertyInfo Loader instead.
        'mappings: for mapping in doctrine_metadata.field_mappings.values() {
            let mut enabled_for_property = enabled_for_class;
            let mut length_constraint: Option<ConstraintRef> = None;
            for property_metadata in metadata.get_property_metadata(&mapping.field_name) {
                // Enabling or disabling auto-mapping explicitly always takes precedence
                match property_metadata.get_auto_mapping_strategy() {
                    AutoMappingStrategy::Disabled => continue 'mappings,
                    AutoMappingStrategy::Enabled => enabled_for_property = true,
                    AutoMappingStrategy::None => {}
                }

                for constraint in property_metadata.get_constraints() {
                    if constraint.class().eq_ignore_ascii_case(Length::CLASS) {
                        length_constraint = Some(constraint);
                    }
                }
            }

            if !enabled_for_property {
                continue;
            }

            if mapping.unique == Some(true) && !existing_unique_fields.contains(&mapping.field_name)
            {
                metadata
                    .add_constraint(Arc::new(UniqueEntity::new(mapping.field_name.as_str())))?;
                loaded = true;
            }

            let Some(length) = mapping.length else {
                continue;
            };
            if mapping.enum_type.is_some() || !["string", "text"].contains(&mapping.r#type.as_str())
            {
                continue;
            }

            match length_constraint {
                None => {
                    if mapping.original_class.is_some()
                        && let Some(declared_field) = &mapping.declared_field
                        && !declared_field.contains('.')
                    {
                        metadata.add_property_constraint(
                            declared_field,
                            Arc::new(Valid::new(
                                symfony_validator::constraints::Common::default(),
                                None,
                            )),
                        )?;
                        loaded = true;
                    } else if property_exists(&class_name, &mapping.field_name)
                        && (!doctrine_metadata.is_mapped_superclass
                            || is_private(&class_name, &mapping.field_name))
                    {
                        let constraint = Length::new(LengthOptions {
                            max: Some(length),
                            ..LengthOptions::default()
                        })?;
                        metadata
                            .add_property_constraint(&mapping.field_name, Arc::new(constraint))?;
                        loaded = true;
                    }
                }
                Some(constraint) => {
                    // If a Length constraint exists and no max length has been explicitly defined, set it
                    if let Some(existing) = downcast::<Length>(&constraint)
                        && existing.max.is_none()
                    {
                        let mut with_max = existing.clone();
                        with_max.max = Some(length);
                        let with_max: ConstraintRef = Arc::new(with_max);
                        metadata.replace_constraint(&constraint, &with_max);
                    }
                }
            }
        }

        Ok(loaded)
    }
}

/// `$metadata->getReflectionClass()->getProperty($name)->isPrivate()`.
fn is_private(class: &str, name: &str) -> bool {
    class_info(class).is_some_and(|info| {
        info.properties
            .iter()
            .any(|p| p.name == name && p.visibility == Visibility::Private)
    })
}
