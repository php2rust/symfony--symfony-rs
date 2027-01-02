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

use php2rs_compatibility_tools::value::reflection::{ClassInfo, Type};
use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, Value};
#[cfg(feature = "property-access")]
use symfony_property_info::extractor::reflection_extractor::{
    ALLOW_MAGIC_GET, ALLOW_MAGIC_SET, ALLOW_PUBLIC, ReflectionExtractor,
};
#[cfg(feature = "property-access")]
use symfony_property_info::{
    PropertyReadInfoExtractor, PropertyWriteInfoExtractor, ReadType, WriteType,
};

use crate::class_hierarchy::{get_property_from_hierarchy, named_type};
use crate::exception::{Class, Error, Result};
use crate::metadata::property_type_mapping_metadata_factory::context_text;
#[cfg(feature = "property-access")]
use crate::metadata::reflection_property_metadata_factory::accessor_context;
use crate::metadata::{Mapping, ObjectMapperMetadataFactoryInterface};
#[cfg(feature = "property-access")]
use crate::object_mapper::PropertyAccessor;
use crate::php;
use crate::transform::MapEnum;

/// `final class EnumMappingMetadataFactory`.
pub struct EnumMappingMetadataFactory {
    inner: Arc<dyn ObjectMapperMetadataFactoryInterface>,
    #[cfg(feature = "property-access")]
    read_info_extractor: Option<Arc<dyn PropertyReadInfoExtractor>>,
    #[cfg(feature = "property-access")]
    write_info_extractor: Option<Arc<dyn PropertyWriteInfoExtractor>>,
}

impl EnumMappingMetadataFactory {
    /// `new EnumMappingMetadataFactory($inner)`.
    pub fn new(inner: Arc<dyn ObjectMapperMetadataFactoryInterface>) -> Self {
        Self {
            inner,
            #[cfg(feature = "property-access")]
            read_info_extractor: None,
            #[cfg(feature = "property-access")]
            write_info_extractor: None,
        }
    }

    /// The factory with `$propertyAccessor`, the accessor the mapper reads
    /// the source and writes the target with, and with the extractors that
    /// the accessor uses to read and to write (default: a
    /// [`ReflectionExtractor`]).
    #[cfg(feature = "property-access")]
    #[must_use]
    pub fn with_property_accessor(
        mut self,
        property_accessor: Option<&PropertyAccessor>,
        read_info_extractor: Option<Arc<dyn PropertyReadInfoExtractor>>,
        write_info_extractor: Option<Arc<dyn PropertyWriteInfoExtractor>>,
    ) -> Self {
        // the extractors describe what the accessor does only when it is not
        // decorated or extended
        if !property_accessor.is_some_and(|accessor| accessor.is_property_accessor()) {
            self.read_info_extractor = None;
            self.write_info_extractor = None;
            return self;
        }
        let extractor = |mutator_prefixes: &[&str]| {
            Arc::new(ReflectionExtractor::new(
                Some(mutator_prefixes.iter().map(|p| (*p).to_owned()).collect()),
                None,
                None,
                false,
                ALLOW_PUBLIC,
                None,
                ALLOW_MAGIC_GET | ALLOW_MAGIC_SET,
            ))
        };
        self.read_info_extractor = Some(read_info_extractor.unwrap_or_else(|| extractor(&[]) as _));
        self.write_info_extractor =
            Some(write_info_extractor.unwrap_or_else(|| extractor(&["set"]) as _));
        self
    }

    /// `getSourceTypeName()`: the type of the value the mapper reads, the
    /// return type of the getter when the property accessor reads one.
    #[cfg(feature = "property-access")]
    fn get_source_type_name(&self, class: &str, property: &str) -> Result<Option<String>> {
        let Some(extractor) = &self.read_info_extractor else {
            return get_property_type_name(class, property);
        };
        let refl = reflection_class(class)?;
        let read_info = extractor
            .get_read_info(&refl, property, &accessor_context(None))
            .map_err(|error| Error::from(Thrown::from(error)))?;
        // a getter answered by __call() has no return type to read
        let getter = read_info
            .filter(|info| info.get_type() == ReadType::Method)
            .and_then(|info| refl.get_method(info.get_name()).cloned());
        // a getter without a precise return type is expected to return the
        // property
        match getter
            .as_ref()
            .and_then(|getter| getter.return_type.as_ref())
            .and_then(named_type)
            .and_then(Type::name)
        {
            None | Some("mixed") => get_property_type_name(class, property),
            Some(name) => Ok(Some(name.to_owned())),
        }
    }

    /// `getTargetTypeName()`: the type of the value the mapper writes, the
    /// type of the argument of the setter when the property accessor calls
    /// one.
    #[cfg(feature = "property-access")]
    fn get_target_type_name(&self, class: &str, property: &str) -> Result<Option<String>> {
        let Some(extractor) = &self.write_info_extractor else {
            return get_property_type_name(class, property);
        };
        let refl = reflection_class(class)?;
        // a value that is passed to the constructor is not passed to the
        // setter
        if refl
            .constructor()
            .is_some_and(|c| c.parameters.iter().any(|p| p.name == property))
        {
            return get_property_type_name(class, property);
        }
        let write_info = extractor
            .get_write_info(&refl, property, &accessor_context(Some(false)))
            .map_err(|error| Error::from(Thrown::from(error)))?;
        // a setter answered by __call() has no argument type to read
        let setter = write_info
            .filter(|info| info.get_type() == WriteType::Method)
            .and_then(|info| {
                let name = info.get_name().ok()?;
                refl.get_method(name).cloned()
            });
        let ty = setter
            .as_ref()
            .and_then(|setter| setter.parameters.first())
            .and_then(|parameter| parameter.ty.as_ref());
        match ty {
            // a setter that accepts several types converts them itself
            Some(ty) if ty.to_string() != "mixed" => {
                Ok(named_type(ty).and_then(Type::name).map(str::to_owned))
            }
            // a setter without a precise type is expected to receive the
            // type of the property
            _ => get_property_type_name(class, property),
        }
    }

    #[cfg(not(feature = "property-access"))]
    #[expect(clippy::unused_self, reason = "the property accessor is a feature")]
    fn get_source_type_name(&self, class: &str, property: &str) -> Result<Option<String>> {
        get_property_type_name(class, property)
    }

    #[cfg(not(feature = "property-access"))]
    #[expect(clippy::unused_self, reason = "the property accessor is a feature")]
    fn get_target_type_name(&self, class: &str, property: &str) -> Result<Option<String>> {
        get_property_type_name(class, property)
    }

    /// `detectEnumMapping()` for the types of two properties.
    fn map_enum_between(
        &self,
        (source, source_property): (&str, &str),
        (target, target_property): (&str, &str),
    ) -> Result<Option<Value>> {
        let source_type = self.get_source_type_name(source, source_property)?;
        let target_type = self.get_target_type_name(target, target_property)?;
        match (source_type, target_type) {
            (Some(source_type), Some(target_type)) => {
                detect_enum_mapping(&source_type, &target_type)
            }
            _ => Ok(None),
        }
    }
}

/// `new \ReflectionClass($class)`.
fn reflection_class(class: &str) -> Result<ClassInfo> {
    php::class_info(class).ok_or_else(|| {
        Thrown::new(
            "ReflectionException",
            format!("Class \"{class}\" does not exist"),
            -1,
        )
        .into()
    })
}

/// The name of the type of a property, when it is one named type.
fn get_property_type_name(class: &str, property: &str) -> Result<Option<String>> {
    let refl = reflection_class(class)?;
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
                self.map_enum_between((&source, source_property), (&target, target_property))?
            {
                mapping.transform = map_enum;
            }
        }

        if !has_mapping_for_target
            && let Some(map_enum) =
                self.map_enum_between((&source, property), (&target, property))?
        {
            mappings.push(Mapping::new(None, None, Value::Null, map_enum, None));
        }
        Ok(mappings)
    }
}
