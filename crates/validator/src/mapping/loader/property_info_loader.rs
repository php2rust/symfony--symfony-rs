//! Port of Symfony\Component\Validator\Mapping\Loader\PropertyInfoLoader.php
//! and AutoMappingTrait.php: guesses and loads the appropriate
//! constraints (`Type`, `NotNull`, `All`) from symfony-property-info's
//! extractors.
//!
//! PHP sets `$allConstraint->constraints` on the `All` constraint the
//! metadata holds; here the metadata gets a new `All` in its place
//! ([`ClassMetadata::replace_constraint`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/Loader/PropertyInfoLoader.php Mapping/Loader/AutoMappingTrait.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use symfony_property_info::{
    Context, PropertyAccessExtractor, PropertyListExtractor, PropertyTypeExtractor,
};
use symfony_type_info::ty::Identifier;
use symfony_type_info::{Type as TypeInfoType, TypeIdentifier};

use super::LoaderInterface;
use crate::constraint::ConstraintRef;
use crate::constraints::all::All;
use crate::constraints::composite::Nested;
use crate::constraints::not_blank::NotBlank;
use crate::constraints::not_null::NotNull;
use crate::constraints::type_constraint::Type;
use crate::constraints::{Common, Names};
use crate::exception::Error;
use crate::mapping::MetadataInterface as _;
use crate::mapping::class_metadata::ClassMetadata;
use crate::mapping::generic_metadata::AutoMappingStrategy;
use crate::mapping::member_metadata::{class_info, property_exists};

/// `final class PropertyInfoLoader implements LoaderInterface`.
pub struct PropertyInfoLoader {
    list_extractor: Arc<dyn PropertyListExtractor>,
    type_extractor: Arc<dyn PropertyTypeExtractor>,
    access_extractor: Arc<dyn PropertyAccessExtractor>,
    class_validator_regexp: Option<String>,
}

impl std::fmt::Debug for PropertyInfoLoader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PropertyInfoLoader")
            .field("class_validator_regexp", &self.class_validator_regexp)
            .finish_non_exhaustive()
    }
}

impl PropertyInfoLoader {
    /// `PropertyInfoLoader::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Validator\\Mapping\\Loader\\PropertyInfoLoader";

    /// `new PropertyInfoLoader($listExtractor, $typeExtractor,
    /// $accessExtractor, $classValidatorRegexp)`.
    pub fn new(
        list_extractor: Arc<dyn PropertyListExtractor>,
        type_extractor: Arc<dyn PropertyTypeExtractor>,
        access_extractor: Arc<dyn PropertyAccessExtractor>,
        class_validator_regexp: Option<String>,
    ) -> Self {
        Self {
            list_extractor,
            type_extractor,
            access_extractor,
            class_validator_regexp,
        }
    }
}

/// `AutoMappingTrait::isAutoMappingEnabledForClass($metadata,
/// $classValidatorRegexp)`.
pub fn is_auto_mapping_enabled_for_class(
    metadata: &ClassMetadata,
    class_validator_regexp: Option<&str>,
) -> Result<bool, Error> {
    // Check if AutoMapping constraint is set first
    let strategy = metadata.get_auto_mapping_strategy();
    if strategy != AutoMappingStrategy::None {
        return Ok(strategy == AutoMappingStrategy::Enabled);
    }

    // Fallback on the config
    let Some(regexp) = class_validator_regexp else {
        return Ok(false);
    };
    Ok(
        crate::constraints::regex::preg_match(regexp, metadata.get_class_name().as_bytes())?
            .unwrap_or(false),
    )
}

/// `$constraint instanceof $class`.
fn is_a(constraint: &ConstraintRef, class: &str) -> bool {
    constraint.class().eq_ignore_ascii_case(class) || constraint.instance_of(class)
}

/// `new Type(type: $type)`.
fn type_constraint(type_: &str) -> Result<ConstraintRef, Error> {
    Ok(Arc::new(Type::new(
        Some(Names::One(type_.to_owned())),
        None,
        Common::default(),
    )?))
}

/// `new NotNull()`.
fn not_null() -> ConstraintRef {
    Arc::new(NotNull::new(None, Common::default()))
}

/// `getTypeConstraint($type)`.
fn get_type_constraint(type_: &TypeInfoType) -> Result<Option<ConstraintRef>, Error> {
    if type_.is_composite() {
        let scalar = type_
            .get_types()
            .unwrap_or_default()
            .iter()
            .all(|composed| {
                composed.is_identified_by(&[
                    Identifier::Type(TypeIdentifier::Int),
                    Identifier::Type(TypeIdentifier::Float),
                    Identifier::Type(TypeIdentifier::String),
                    Identifier::Type(TypeIdentifier::Bool),
                    Identifier::Type(TypeIdentifier::True),
                    Identifier::Type(TypeIdentifier::False),
                    Identifier::Type(TypeIdentifier::Null),
                ])
            });
        return if scalar {
            type_constraint("scalar").map(Some)
        } else {
            Ok(None)
        };
    }

    let mut type_ = type_;
    while let Some(wrapped) = type_.get_wrapped_type() {
        type_ = wrapped;
    }

    if let TypeInfoType::Object(object) = type_ {
        return type_constraint(object.get_class_name()).map(Some);
    }

    if let TypeInfoType::Builtin(builtin) = type_
        && builtin.get_type_identifier() != TypeIdentifier::Mixed
    {
        return type_constraint(builtin.get_type_identifier().value()).map(Some);
    }

    Ok(None)
}

/// `handleAllConstraint($property, $allConstraint, $type, $metadata)`.
fn handle_all_constraint(
    property: &str,
    all_constraint: Option<&ConstraintRef>,
    type_: &TypeInfoType,
    metadata: &mut ClassMetadata,
) -> Result<(), Error> {
    let mut contains_type_constraint = false;
    let mut contains_not_null_constraint = false;
    let all = all_constraint.and_then(|c| c.downcast_ref::<All>());
    if let Some(all) = all {
        for constraint in &all.constraints {
            if is_a(constraint, Type::CLASS) {
                contains_type_constraint = true;
            } else if is_a(constraint, NotNull::CLASS) {
                contains_not_null_constraint = true;
            }
        }
    }

    let mut constraints = Vec::new();
    if !contains_not_null_constraint && !type_.is_nullable() {
        constraints.push(not_null());
    }

    if !contains_type_constraint && let Some(type_constraint) = get_type_constraint(type_)? {
        constraints.push(type_constraint);
    }

    if constraints.is_empty() {
        return Ok(());
    }

    if let (Some(old), Some(all)) = (all_constraint, all) {
        let mut merged = all.clone();
        merged.constraints.extend(constraints);
        let merged: ConstraintRef = Arc::new(merged);
        metadata.replace_constraint(old, &merged);
    } else {
        let all = All::new(
            constraints.into_iter().map(Nested::Constraint).collect(),
            Common::default(),
        )?;
        metadata.add_property_constraint(property, Arc::new(all))?;
    }
    Ok(())
}

impl LoaderInterface for PropertyInfoLoader {
    fn load_class_metadata(&self, metadata: &mut ClassMetadata) -> Result<bool, Error> {
        let class_name = metadata.get_class_name().to_owned();
        let context = Context::default();
        let Some(properties) = self
            .list_extractor
            .get_properties(&class_name, &context)
            .map_err(Thrown::from)?
            .filter(|properties| !properties.is_empty())
        else {
            return Ok(false);
        };

        let mut loaded = false;
        let enabled_for_class =
            is_auto_mapping_enabled_for_class(metadata, self.class_validator_regexp.as_deref())?;
        'properties: for property in properties {
            if self
                .access_extractor
                .is_writable(&class_name, &property, &context)
                .map_err(Thrown::from)?
                == Some(false)
            {
                continue;
            }

            if !property_exists(&class_name, &property) {
                continue;
            }

            // a virtual property that cannot be read
            if class_info(&class_name).is_some_and(|info| {
                info.properties
                    .iter()
                    .any(|p| p.name == property && p.is_virtual() && !p.hooks.has_get())
            }) {
                continue;
            }

            let mut enabled_for_property = enabled_for_class;
            let mut has_type_constraint = false;
            let mut has_not_null_constraint = false;
            let mut has_not_blank_constraint = false;
            let mut all_constraint = None;
            for property_metadata in metadata.get_property_metadata(&property) {
                // Enabling or disabling auto-mapping explicitly always takes precedence
                match property_metadata.get_auto_mapping_strategy() {
                    AutoMappingStrategy::Disabled => continue 'properties,
                    AutoMappingStrategy::Enabled => enabled_for_property = true,
                    AutoMappingStrategy::None => {}
                }

                for constraint in property_metadata.get_constraints() {
                    if is_a(&constraint, Type::CLASS) {
                        has_type_constraint = true;
                    } else if is_a(&constraint, NotNull::CLASS) {
                        has_not_null_constraint = true;
                    } else if is_a(&constraint, NotBlank::CLASS) {
                        has_not_blank_constraint = true;
                    } else if is_a(&constraint, All::CLASS) {
                        all_constraint = Some(constraint);
                    }
                }
            }

            if !enabled_for_property {
                continue;
            }

            let type_ = self
                .type_extractor
                .get_type(&class_name, &property, &context)
                .map_err(|exception| {
                    Error::php(Thrown::new(exception.class(), exception.message(), 0))
                })?;
            let Some(mut type_) = type_ else {
                continue;
            };

            loaded = true;

            if has_type_constraint {
                continue;
            }

            let nullable = type_.is_nullable();

            for _ in 0..2 {
                if let TypeInfoType::Nullable(nullable) = &type_ {
                    type_ = nullable.get_wrapped_type().clone();
                }
            }

            if let Some(collection) = type_.as_collection() {
                handle_all_constraint(
                    &property,
                    all_constraint.as_ref(),
                    &collection.get_collection_value_type(),
                    metadata,
                )?;
            }

            if let Some(type_constraint) = get_type_constraint(&type_)? {
                metadata.add_property_constraint(&property, type_constraint)?;
            }

            if !nullable && !has_not_blank_constraint && !has_not_null_constraint {
                metadata.add_property_constraint(&property, not_null())?;
            }
        }

        Ok(loaded)
    }
}
