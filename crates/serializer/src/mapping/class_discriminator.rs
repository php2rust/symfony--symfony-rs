//! Port of Symfony\Component\Serializer\Mapping\ClassDiscriminatorMapping.php
//! and ClassDiscriminatorFromClassMetadata.php: which class a type
//! property's value stands for, and the other way around.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Mapping/ClassDiscriminatorMapping.php Mapping/ClassDiscriminatorResolverInterface.php Mapping/ClassDiscriminatorFromClassMetadata.php

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::{Arc, PoisonError, RwLock};

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Value};

use crate::mapping::factory::ClassMetadataFactoryInterface;
use crate::normalizer::property_normalizer::{get_value, reflection_class, stored_value};
use crate::{ClassOrObject, Result, php};

/// `ClassDiscriminatorMapping`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassDiscriminatorMapping {
    type_property: String,
    types_mapping: Vec<(String, String)>,
    default_type: Option<String>,
}

impl ClassDiscriminatorMapping {
    /// `new ClassDiscriminatorMapping($typeProperty, $typesMapping,
    /// $defaultType)`: subclasses sort before their parents.
    pub fn new(
        type_property: &str,
        types_mapping: Vec<(String, String)>,
        default_type: Option<String>,
    ) -> Self {
        let mut types_mapping = types_mapping;
        types_mapping.sort_by(|(_, a), (_, b)| {
            // Upstream's callback answers -1 for a class and itself; PHP's
            // sort keeps such entries in their order.
            match (php::is_a(a, b), php::is_a(b, a)) {
                (true, false) => Ordering::Less,
                (false, true) => Ordering::Greater,
                _ => Ordering::Equal,
            }
        });
        Self {
            type_property: type_property.to_owned(),
            types_mapping,
            default_type,
        }
    }

    /// `getTypeProperty()`.
    pub fn get_type_property(&self) -> &str {
        &self.type_property
    }

    /// `getClassForType($type)`.
    pub fn get_class_for_type(&self, ty: &str) -> Option<&str> {
        self.types_mapping
            .iter()
            .find(|(t, _)| t == ty)
            .map(|(_, class)| class.as_str())
    }

    /// `getMappedObjectType($object)`.
    pub fn get_mapped_object_type(&self, object: ClassOrObject<'_>) -> Option<&str> {
        let (mapped_type, mapped_class) = self
            .types_mapping
            .iter()
            .find(|(_, class)| object.is_a(class))?;
        // several types can map to the same class, in which case the value carried by the object
        // decides which of them is used
        if let ClassOrObject::Object(object) = object
            && let Some(value) = self.carried_type(object)
            && let Some((ty, class)) = self.types_mapping.iter().find(|(ty, _)| *ty == value)
            && class == mapped_class
        {
            return Some(ty);
        }
        Some(mapped_type)
    }

    /// The value of the type property of `object`, when it has one that
    /// is initialized and holds a string, an integer or a backed enum.
    fn carried_type(&self, object: &Object) -> Option<String> {
        let info = reflection_class(object.class(), Some(object))?;
        // the private properties of the parent classes are not visible from the class of the object
        let declared = info.get_property(&self.type_property).cloned().or_else(|| {
            info.parents.iter().find_map(|parent| {
                php::class_info(parent)?
                    .get_property(&self.type_property)
                    .cloned()
            })
        });
        let value = if let Some(property) = &declared {
            // `ReflectionProperty::getValue()` throws for a property that
            // is not initialized.
            if !property.hooks.has_get() {
                stored_value(object, &property.name)?;
            }
            get_value(object, property).ok()?
        } else {
            // A property that the object got at run time.
            stored_value(object, &self.type_property)?
        };
        let value = match &value {
            Value::Object(case) => case.downcast_ref::<EnumCase>()?.value()?.clone(),
            other => other.clone(),
        };
        match value {
            Value::String(ty) => Some(ty.to_string_lossy().into_owned()),
            Value::Int(ty) => Some(ty.to_string()),
            _ => None,
        }
    }

    /// `getTypesMapping()`: type => class.
    pub fn get_types_mapping(&self) -> &[(String, String)] {
        &self.types_mapping
    }

    /// `getDefaultType()`.
    pub fn get_default_type(&self) -> Option<&str> {
        self.default_type.as_deref()
    }
}

impl PhpObject for ClassDiscriminatorMapping {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Serializer\\Mapping\\ClassDiscriminatorMapping"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `ClassDiscriminatorResolverInterface`.
pub trait ClassDiscriminatorResolverInterface: Send + Sync {
    /// `getMappingForClass($class)`.
    ///
    /// # Errors
    ///
    /// What loading the class metadata throws.
    fn get_mapping_for_class(&self, class: &str) -> Result<Option<ClassDiscriminatorMapping>>;

    /// `getMappingForMappedObject($object)`.
    ///
    /// # Errors
    ///
    /// What loading the class metadata throws.
    fn get_mapping_for_mapped_object(
        &self,
        object: ClassOrObject<'_>,
    ) -> Result<Option<ClassDiscriminatorMapping>>;

    /// `getTypeForMappedObject($object)`.
    ///
    /// # Errors
    ///
    /// What loading the class metadata throws.
    fn get_type_for_mapped_object(&self, object: ClassOrObject<'_>) -> Result<Option<String>> {
        Ok(self
            .get_mapping_for_mapped_object(object)?
            .and_then(|mapping| mapping.get_mapped_object_type(object).map(str::to_owned)))
    }
}

/// `ClassDiscriminatorFromClassMetadata`.
pub struct ClassDiscriminatorFromClassMetadata {
    class_metadata_factory: Arc<dyn ClassMetadataFactoryInterface>,
    mapping_for_mapped_object_cache: RwLock<HashMap<String, Option<ClassDiscriminatorMapping>>>,
}

impl std::fmt::Debug for ClassDiscriminatorFromClassMetadata {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClassDiscriminatorFromClassMetadata")
            .finish_non_exhaustive()
    }
}

impl ClassDiscriminatorFromClassMetadata {
    /// `new ClassDiscriminatorFromClassMetadata($classMetadataFactory)`.
    pub fn new(class_metadata_factory: Arc<dyn ClassMetadataFactoryInterface>) -> Self {
        Self {
            class_metadata_factory,
            mapping_for_mapped_object_cache: RwLock::new(HashMap::new()),
        }
    }

    fn resolve_mapping_for_mapped_object(
        &self,
        object: ClassOrObject<'_>,
    ) -> Result<Option<ClassDiscriminatorMapping>> {
        if self.class_metadata_factory.has_metadata_for(object) {
            let metadata = self.class_metadata_factory.get_metadata_for(object)?;
            if let Some(mapping) = metadata.get_class_discriminator_mapping() {
                return Ok(Some(mapping.clone()));
            }
        }
        let class = object.class();
        let info = match object {
            ClassOrObject::Object(o) => o.class_info().cloned().or_else(|| php::class_info(class)),
            ClassOrObject::Class(c) => php::class_info(c),
        };
        let (parent, interfaces) = info.map_or_else(
            || (None, Vec::new()),
            |info| (info.parent().map(str::to_owned), info.interfaces),
        );
        if let Some(parent) = parent
            && let Some(mapping) =
                self.get_mapping_for_mapped_object(ClassOrObject::Class(&parent))?
        {
            return Ok(Some(mapping));
        }
        for interface in &interfaces {
            if let Some(mapping) =
                self.get_mapping_for_mapped_object(ClassOrObject::Class(interface))?
            {
                return Ok(Some(mapping));
            }
        }
        Ok(None)
    }
}

impl ClassDiscriminatorResolverInterface for ClassDiscriminatorFromClassMetadata {
    fn get_mapping_for_class(&self, class: &str) -> Result<Option<ClassDiscriminatorMapping>> {
        if self
            .class_metadata_factory
            .has_metadata_for(ClassOrObject::Class(class))
        {
            return Ok(self
                .class_metadata_factory
                .get_metadata_for(ClassOrObject::Class(class))?
                .get_class_discriminator_mapping()
                .cloned());
        }
        Ok(None)
    }

    fn get_mapping_for_mapped_object(
        &self,
        object: ClassOrObject<'_>,
    ) -> Result<Option<ClassDiscriminatorMapping>> {
        let cache_key = object.class().to_owned();
        if let Some(cached) = self
            .mapping_for_mapped_object_cache
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&cache_key)
        {
            return Ok(cached.clone());
        }
        let mapping = self.resolve_mapping_for_mapped_object(object)?;
        self.mapping_for_mapped_object_cache
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(cache_key, mapping.clone());
        Ok(mapping)
    }
}
