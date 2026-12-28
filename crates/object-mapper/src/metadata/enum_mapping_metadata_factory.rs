//! Port of
//! Symfony\Component\ObjectMapper\Metadata\EnumMappingMetadataFactory.php:
//! converts between a backed enum and its scalar type (both ways) when
//! one of the two mapped properties has the enum type and the other one
//! the scalar type.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Metadata/EnumMappingMetadataFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::Type;
use php2rs_compatibility_tools::value::{Object, PhpArray, Value};

use crate::class_hierarchy::{get_property_from_hierarchy, named_type};
use crate::exception::{Class, Error, Result};
use crate::metadata::property_type_mapping_metadata_factory::context_text;
use crate::metadata::{Mapping, ObjectMapperMetadataFactoryInterface};
use crate::php;
use crate::transform::MapEnum;

/// `final class EnumMappingMetadataFactory`.
pub struct EnumMappingMetadataFactory {
    inner: Arc<dyn ObjectMapperMetadataFactoryInterface>,
}

impl EnumMappingMetadataFactory {
    /// `new EnumMappingMetadataFactory($inner)`.
    pub fn new(inner: Arc<dyn ObjectMapperMetadataFactoryInterface>) -> Self {
        Self { inner }
    }
}

/// The name of the type of a property, when it is one named type.
fn get_property_type_name(class: &str, property: &str) -> Result<Option<String>> {
    let refl = php::class_info(class).ok_or_else(|| {
        php2rs_compatibility_tools::value::Thrown::new(
            "ReflectionException",
            format!("Class \"{class}\" does not exist"),
            -1,
        )
    })?;
    let property = get_property_from_hierarchy(&refl, property);
    let ty = property.as_ref().and_then(|p| p.ty.as_ref());
    Ok(ty
        .and_then(named_type)
        .and_then(Type::name)
        .map(str::to_owned))
}

/// The backing type of a backed enum.
fn resolve_backing_type(cases: &[Object]) -> Option<&'static str> {
    let case = cases.first()?;
    let case = case.downcast_ref::<php2rs_compatibility_tools::value::object::EnumCase>()?;
    match case.value()? {
        Value::Int(_) => Some("int"),
        _ => Some("string"),
    }
}

fn detect_enum_mapping(source_type: &str, target_type: &str) -> Result<Option<Value>> {
    let is_scalar = |ty: &str| matches!(ty, "int" | "string");
    let (enum_type, cases, scalar_type) =
        match (php::enum_cases(source_type), php::enum_cases(target_type)) {
            (Some(cases), _) if is_scalar(target_type) => (source_type, cases, target_type),
            (_, Some(cases)) if is_scalar(source_type) => (target_type, cases, source_type),
            _ => return Ok(None),
        };
    let error = |message| Err(Error::new(Class::MappingTransform, message));
    let Some(backing_type) = resolve_backing_type(&cases) else {
        return error(format!(
            "Cannot convert enum \"{enum_type}\" to/from scalar. Only BackedEnum can be converted."
        ));
    };
    if backing_type != scalar_type {
        return error(format!(
            "Type mismatch: enum \"{enum_type}\" is backed by \"{backing_type}\", but scalar type is \"{scalar_type}\"."
        ));
    }
    Ok(Some(Value::new_object(MapEnum::new(target_type))))
}

/// `detectEnumMapping()` for the types of two properties.
fn map_enum_between(
    (source, source_property): (&str, &str),
    (target, target_property): (&str, &str),
) -> Result<Option<Value>> {
    let source_type = get_property_type_name(source, source_property)?;
    let target_type = get_property_type_name(target, target_property)?;
    match (source_type, target_type) {
        (Some(source_type), Some(target_type)) => detect_enum_mapping(&source_type, &target_type),
        _ => Ok(None),
    }
}

impl ObjectMapperMetadataFactoryInterface for EnumMappingMetadataFactory {
    fn create(
        &self,
        object: &Object,
        property: Option<&str>,
        context: &PhpArray,
    ) -> Result<Vec<Mapping>> {
        let mut mappings = self.inner.create(object, property, context)?;
        let (Some(property), Some(source), Some(target)) = (
            property.filter(|p| !p.is_empty() && *p != "0"),
            context_text(context, "source"),
            context_text(context, "target"),
        ) else {
            return Ok(mappings);
        };

        let mut has_mapping_for_target = false;
        for mapping in &mut mappings {
            let target_class = mapping.for_target_class();
            if target_class.is_some_and(|class| !php::is_a(&target, class)) {
                continue;
            }
            // a mapping that a target class declares for another of its
            // properties doesn't replace the copy by name
            if target_class.is_none() || mapping.target.as_deref() == Some(property) {
                has_mapping_for_target = true;
            }
            // a transform receives the enum as is, and a disabled mapping
            // writes nothing
            if !mapping.transform.is_null() || matches!(mapping.if_, Value::Bool(false)) {
                continue;
            }
            let (source_property, target_property) = if object.class() == source {
                (property, mapping.target.as_deref().unwrap_or(property))
            } else {
                (mapping.source.as_deref().unwrap_or(property), property)
            };
            if let Some(map_enum) =
                map_enum_between((&source, source_property), (&target, target_property))?
            {
                mapping.transform = map_enum;
            }
        }

        if !has_mapping_for_target
            && let Some(map_enum) = map_enum_between((&source, property), (&target, property))?
        {
            mappings.push(Mapping::new(None, None, Value::Null, map_enum, None));
        }
        Ok(mappings)
    }
}
