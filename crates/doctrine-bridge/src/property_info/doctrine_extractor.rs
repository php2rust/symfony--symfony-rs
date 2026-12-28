//! Port of Symfony\Bridge\Doctrine\PropertyInfo\DoctrineExtractor:
//! extracts data using Doctrine ORM and ODM metadata.
//!
//! The ORM's class metadata is the only kind here (no ODM): every
//! `$metadata instanceof ClassMetadata` check is true.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge PropertyInfo/DoctrineExtractor.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::mapping::ClassMetadata;
use php2rust_doctrine_orm::mapping::association_mapping::AssociationMapping;
use symfony_property_info::{
    Context, PropertyAccessExtractor, PropertyListExtractor, PropertyTypeExtractor,
};
use symfony_type_info::{Exception, IsList, Type, TypeIdentifier};

/// `Doctrine\Common\Collections\Collection`.
const COLLECTION: &str = "Doctrine\\Common\\Collections\\Collection";

/// `ClassMetadata::GENERATOR_TYPE_NONE`.
const GENERATOR_TYPE_NONE: i64 = 5;

/// The classes of the mapping exceptions `getMetadata()` catches.
const MAPPING_EXCEPTIONS: [&str; 2] = [
    "Doctrine\\Persistence\\Mapping\\MappingException",
    "Doctrine\\ORM\\Mapping\\MappingException",
];

/// `class DoctrineExtractor implements PropertyListExtractorInterface,
/// PropertyTypeExtractorInterface, PropertyAccessExtractorInterface`.
pub struct DoctrineExtractor {
    entity_manager: Arc<dyn EntityManagerInterface>,
}

impl fmt::Debug for DoctrineExtractor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DoctrineExtractor").finish_non_exhaustive()
    }
}

fn thrown(e: Thrown) -> Exception {
    Exception::Thrown(e)
}

impl DoctrineExtractor {
    /// `DoctrineExtractor::class`.
    pub const CLASS: &'static str = "Symfony\\Bridge\\Doctrine\\PropertyInfo\\DoctrineExtractor";

    /// `new DoctrineExtractor($entityManager)`.
    pub fn new(entity_manager: Arc<dyn EntityManagerInterface>) -> Self {
        Self { entity_manager }
    }

    /// `getMetadata($class)`: `None` for a class that is not mapped.
    fn get_metadata(&self, class: &str) -> Result<Option<Arc<ClassMetadata>>, Thrown> {
        match self.entity_manager.get_class_metadata(class) {
            Ok(metadata) => Ok(Some(metadata)),
            Err(e) if MAPPING_EXCEPTIONS.contains(&e.class.as_str()) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// `getType()`, with what upstream throws.
    pub fn try_get_type(&self, class: &str, property: &str) -> Result<Option<Type>, Exception> {
        let Some(metadata) = self.get_metadata(class).map_err(thrown)? else {
            return Ok(None);
        };
        let metadata = metadata.read();

        if metadata.has_association(property) {
            let class = metadata
                .get_association_target_class(property)
                .map_err(thrown)?;

            if metadata.is_single_valued_association(property) {
                let association_mapping =
                    metadata.get_association_mapping(property).map_err(thrown)?;
                let nullable = is_association_nullable(association_mapping);

                let ty = Type::object_of(&class);
                return Ok(Some(if nullable { Type::nullable(ty)? } else { ty }));
            }

            let mut collection_key_type = Some(TypeIdentifier::Int);

            let association_mapping = metadata.get_association_mapping(property).map_err(thrown)?;
            if let Some(index_by) = association_mapping
                .index_by
                .clone()
                .filter(|i| !i.is_empty())
            {
                collection_key_type =
                    self.index_by_type(&association_mapping.target_entity, &index_by)?;

                // A PHP array key can never be an object: leave the key
                // type unknown rather than claiming one the collection
                // can't have.
                if collection_key_type == Some(TypeIdentifier::Object) {
                    collection_key_type = None;
                }
            }

            return Ok(Some(Type::collection(
                Type::object_of(COLLECTION),
                Some(Type::object_of(&class)),
                collection_key_type.map(Type::builtin),
                IsList::No,
            )?));
        }

        if let Some(embedded) = metadata.embedded_classes.get(property) {
            return Ok(Some(Type::object_of(&embedded.class)));
        }

        if !metadata.has_field(property) {
            return Ok(None);
        }

        let Some(type_of_field) = metadata.get_type_of_field(property) else {
            return Ok(None);
        };

        let Some(type_identifier) = get_type_identifier(&type_of_field) else {
            return Ok(None);
        };

        let nullable = metadata.is_nullable(property).map_err(thrown)?;
        let maybe_nullable = |ty: Type| -> Result<Type, Exception> {
            if nullable { Type::nullable(ty) } else { Ok(ty) }
        };

        if type_of_field == "bigint" {
            return Ok(Some(maybe_nullable(Type::union(vec![
                Type::int(),
                Type::string(),
            ])?)?));
        }

        let enum_type = match &metadata
            .get_field_mapping(property)
            .map_err(thrown)?
            .enum_type
        {
            Some(enum_class) => Some(maybe_nullable(Type::enum_of(enum_class, None)?)?),
            None => None,
        };

        let builtin_type = maybe_nullable(Type::builtin(type_identifier))?;

        Ok(match type_identifier {
            TypeIdentifier::Object => match type_of_field.as_str() {
                "date" | "datetime" | "datetimetz" | "vardatetime" | "time" => {
                    Some(maybe_nullable(Type::object_of("DateTime"))?)
                }
                "date_immutable"
                | "datetime_immutable"
                | "datetimetz_immutable"
                | "time_immutable" => Some(maybe_nullable(Type::object_of("DateTimeImmutable"))?),
                "dateinterval" => Some(maybe_nullable(Type::object_of("DateInterval"))?),
                _ => Some(builtin_type),
            },
            TypeIdentifier::Array => match type_of_field.as_str() {
                "array" | "json_array" => {
                    if enum_type.is_some() {
                        None
                    } else {
                        Some(maybe_nullable(Type::array(None, None, IsList::No)?)?)
                    }
                }
                "simple_array" => Some(maybe_nullable(Type::list(Some(
                    enum_type.unwrap_or_else(Type::string),
                ))?)?),
                _ => Some(builtin_type),
            },
            TypeIdentifier::Int | TypeIdentifier::String => Some(enum_type.unwrap_or(builtin_type)),
            _ => Some(builtin_type),
        })
    }

    /// The key type of a collection indexed by `index_by`.
    fn index_by_type(
        &self,
        target_entity: &str,
        index_by: &str,
    ) -> Result<Option<TypeIdentifier>, Exception> {
        let sub_metadata = self
            .entity_manager
            .get_class_metadata(target_entity)
            .map_err(thrown)?;
        let sub = sub_metadata.read();

        // Check if indexBy value is a property
        let mut type_of_field = sub.get_type_of_field(index_by);
        if type_of_field.is_none() {
            let field_name = sub.get_field_for_column(index_by).map_err(thrown)?;
            // Not a property, maybe a column name?
            type_of_field = sub.get_type_of_field(&field_name);
            if type_of_field.is_none() {
                // Maybe the column name is the association join column?
                let association_mapping =
                    sub.get_association_mapping(&field_name).map_err(thrown)?;

                let index_property = sub
                    .get_single_association_referenced_join_column_name(&field_name)
                    .map_err(thrown)?;
                let target = association_mapping.target_entity.clone();
                drop(sub);
                let sub_metadata = self
                    .entity_manager
                    .get_class_metadata(&target)
                    .map_err(thrown)?;
                let sub = sub_metadata.read();

                // Not a property, maybe a column name?
                type_of_field = sub.get_type_of_field(&index_property);
                if type_of_field.is_none() {
                    let field_name = sub.get_field_for_column(&index_property).map_err(thrown)?;
                    type_of_field = sub.get_type_of_field(&field_name);
                }
                return Ok(type_of_field.as_deref().and_then(get_type_identifier));
            }
        }
        Ok(type_of_field.as_deref().and_then(get_type_identifier))
    }
}

impl PropertyListExtractor for DoctrineExtractor {
    fn get_properties(&self, class: &str, _: &Context) -> Result<Option<Vec<String>>, Exception> {
        let Ok(Some(metadata)) = self.get_metadata(class) else {
            return Ok(None);
        };
        let metadata = metadata.read();

        let mut properties = metadata.get_field_names();
        properties.extend(metadata.get_association_names());

        if !metadata.embedded_classes.is_empty() {
            properties.retain(|property| !property.contains('.'));

            properties.extend(metadata.embedded_classes.keys().map(str::to_owned));
        }

        Ok(Some(properties))
    }
}

impl PropertyTypeExtractor for DoctrineExtractor {
    fn get_type(
        &self,
        class: &str,
        property: &str,
        _: &Context,
    ) -> Result<Option<Type>, Exception> {
        self.try_get_type(class, property)
    }
}

impl PropertyAccessExtractor for DoctrineExtractor {
    fn is_readable(&self, _: &str, _: &str, _: &Context) -> Result<Option<bool>, Exception> {
        Ok(None)
    }

    fn is_writable(
        &self,
        class: &str,
        property: &str,
        _: &Context,
    ) -> Result<Option<bool>, Exception> {
        let Ok(Some(metadata)) = self.get_metadata(class) else {
            return Ok(None);
        };
        let metadata = metadata.read();
        if metadata.generator_type == GENERATOR_TYPE_NONE
            || !metadata
                .get_identifier_field_names()
                .iter()
                .any(|name| name == property)
        {
            return Ok(None);
        }

        Ok(Some(false))
    }
}

/// `isAssociationNullable($associationMapping)`.
fn is_association_nullable(association_mapping: &AssociationMapping) -> bool {
    if association_mapping.id == Some(true) {
        return false;
    }

    if association_mapping.join_columns.is_empty() {
        return true;
    }

    !association_mapping
        .join_columns
        .iter()
        .any(|join_column| join_column.nullable == Some(false))
}

/// `getTypeIdentifier($doctrineType)`: the corresponding built-in PHP
/// type.
fn get_type_identifier(doctrine_type: &str) -> Option<TypeIdentifier> {
    Some(match doctrine_type {
        "smallint" | "integer" => TypeIdentifier::Int,
        "float" => TypeIdentifier::Float,
        "bigint" | "string" | "text" | "guid" | "decimal" => TypeIdentifier::String,
        "boolean" => TypeIdentifier::Bool,
        "blob" | "binary" => TypeIdentifier::Resource,
        "date"
        | "datetime"
        | "datetimetz"
        | "vardatetime"
        | "time"
        | "date_immutable"
        | "datetime_immutable"
        | "datetimetz_immutable"
        | "time_immutable"
        | "dateinterval" => TypeIdentifier::Object,
        "simple_array" => TypeIdentifier::Array,
        _ => return None,
    })
}
