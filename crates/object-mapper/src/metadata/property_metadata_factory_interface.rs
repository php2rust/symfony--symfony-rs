//! Port of
//! Symfony\Component\ObjectMapper\Metadata\PropertyMetadataFactoryInterface.php:
//! the metadata of a property for a mapping from a source to a target:
//! what the mapper needs to know about the property that does not depend
//! on the instances.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Metadata/PropertyMetadataFactoryInterface.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};

use crate::exception::Result;
use crate::metadata::metadata_values::{flag, integer, list, text, text_value};
use crate::metadata::{Mapping, PropertyReadability};

/// One mapping of a property, with the properties it reads and writes.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the keys of upstream's array"
)]
pub struct PropertyMapping {
    pub mapping: Mapping,
    pub source_property: String,
    pub target_property: String,
    pub source_readability: PropertyReadability,
    /// Whether the source class declares the source property.
    pub source_declared: bool,
    /// The class the target property is typed with.
    pub target_property_class: Option<String>,
    /// Whether the mapper can write the target property with an assignment.
    pub target_writable: bool,
    /// The setter that alone can write the target property.
    pub target_setter: Option<String>,
}

/// The metadata of a property.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the keys of upstream's array"
)]
pub struct PropertyMetadata {
    pub name: String,
    /// Whether the source class declares the property.
    pub source_declared: bool,
    pub readability: PropertyReadability,
    /// The readability for a value that is merged into the target.
    pub merge_readability: PropertyReadability,
    pub mappings: Vec<PropertyMapping>,
    pub target_has_property: bool,
    /// The key of the property in the array cast of an object, `None` when
    /// the source need not be asked whether it is initialized.
    pub initialized_key: Option<String>,
    /// The inbound mapping that the target property itself declares.
    pub same_name_mapping: Option<Mapping>,
    pub target_property_class: Option<String>,
    pub target_writable: bool,
    /// Whether the property accessor can write the property; `None` when
    /// the mapper must ask it for each instance.
    pub target_accessor_writable: Option<bool>,
    pub target_setter: Option<String>,
}

impl PropertyMapping {
    fn to_value(&self) -> Value {
        let mut values = PhpArray::new();
        values.insert("mapping", self.mapping.to_value());
        values.insert("sourceProperty", self.source_property.as_str().into());
        values.insert("targetProperty", self.target_property.as_str().into());
        values.insert("sourceReadability", self.source_readability.value().into());
        values.insert("sourceDeclared", self.source_declared.into());
        values.insert(
            "targetPropertyClass",
            text_value(self.target_property_class.as_deref()),
        );
        values.insert("targetWritable", self.target_writable.into());
        values.insert("targetSetter", text_value(self.target_setter.as_deref()));
        Value::Array(values)
    }

    fn from_value(value: &Value) -> Option<Self> {
        let values = value.as_array()?;
        Some(Self {
            mapping: Mapping::from_value(values.get(&"mapping".into())?)?,
            source_property: text(values, "sourceProperty")??,
            target_property: text(values, "targetProperty")??,
            source_readability: PropertyReadability::from_value(integer(
                values,
                "sourceReadability",
            )?)?,
            source_declared: flag(values, "sourceDeclared")?,
            target_property_class: text(values, "targetPropertyClass")?,
            target_writable: flag(values, "targetWritable")?,
            target_setter: text(values, "targetSetter")?,
        })
    }
}

impl PropertyMetadata {
    /// The metadata as upstream's PHP array.
    pub fn to_value(&self) -> Value {
        let mut values = PhpArray::new();
        values.insert("name", self.name.as_str().into());
        values.insert("sourceDeclared", self.source_declared.into());
        values.insert("readability", self.readability.value().into());
        values.insert("mergeReadability", self.merge_readability.value().into());
        values.insert("mappings", list(&self.mappings, PropertyMapping::to_value));
        values.insert("targetHasProperty", self.target_has_property.into());
        values.insert(
            "initializedKey",
            text_value(self.initialized_key.as_deref()),
        );
        values.insert(
            "sameNameMapping",
            self.same_name_mapping
                .as_ref()
                .map_or(Value::Null, Mapping::to_value),
        );
        values.insert(
            "targetPropertyClass",
            text_value(self.target_property_class.as_deref()),
        );
        values.insert("targetWritable", self.target_writable.into());
        values.insert(
            "targetAccessorWritable",
            self.target_accessor_writable
                .map_or(Value::Null, Value::Bool),
        );
        values.insert("targetSetter", text_value(self.target_setter.as_deref()));
        Value::Array(values)
    }

    /// The metadata an array of [`Self::to_value`] holds.
    pub fn from_value(value: &Value) -> Option<Self> {
        let values = value.as_array()?;
        let readability = |key: &str| PropertyReadability::from_value(integer(values, key)?);
        Some(Self {
            name: text(values, "name")??,
            source_declared: flag(values, "sourceDeclared")?,
            readability: readability("readability")?,
            merge_readability: readability("mergeReadability")?,
            mappings: values
                .get(&"mappings".into())?
                .as_array()?
                .values()
                .map(PropertyMapping::from_value)
                .collect::<Option<_>>()?,
            target_has_property: flag(values, "targetHasProperty")?,
            initialized_key: text(values, "initializedKey")?,
            same_name_mapping: match values.get(&"sameNameMapping".into())? {
                Value::Null => None,
                mapping => Some(Mapping::from_value(mapping)?),
            },
            target_property_class: text(values, "targetPropertyClass")?,
            target_writable: flag(values, "targetWritable")?,
            target_accessor_writable: flag(values, "targetAccessorWritable"),
            target_setter: text(values, "targetSetter")?,
        })
    }
}

/// `PropertyMetadataFactoryInterface`.
pub trait PropertyMetadataFactoryInterface: Send + Sync {
    /// `create($source, $target, $property)`.
    ///
    /// # Errors
    ///
    /// What the metadata factory of the mapper throws.
    fn create(
        &self,
        source: &Object,
        target: &Object,
        property: &str,
    ) -> Result<Arc<PropertyMetadata>>;
}
