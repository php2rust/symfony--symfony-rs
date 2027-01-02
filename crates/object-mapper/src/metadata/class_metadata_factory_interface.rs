//! Port of
//! Symfony\Component\ObjectMapper\Metadata\ClassMetadataFactoryInterface.php:
//! the metadata of a mapping from a source to a target: what the mapper
//! needs to know about the pair that does not depend on the instances.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Metadata/ClassMetadataFactoryInterface.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};

use crate::exception::Result;
use crate::metadata::Mapping;
use crate::metadata::metadata_values::{
    flag, integer, list, mappings_of, text, text_keys, text_value,
};

/// A parameter of the target's constructor.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the keys of upstream's array"
)]
pub struct ConstructorParameterMetadata {
    pub has_default: bool,
    /// The default value, `null` when there is none or when
    /// [`Self::default_creates_object`].
    pub default: Value,
    /// Whether the default value holds a new object: each mapped object
    /// needs its own instance.
    pub default_creates_object: bool,
    /// Whether the target has a readonly property of that name.
    pub read_only: bool,
    pub variadic: bool,
    pub promoted: bool,
    /// Whether the target declares a property with the name and type of
    /// the parameter, or the nullable version of that type.
    pub property_of_the_same_type: bool,
    /// The class the parameter is typed with.
    pub class: Option<String>,
}

impl ConstructorParameterMetadata {
    /// Whether the argument is the value of a property: a promoted
    /// parameter, or one with the name and type of a property.
    pub const fn is_property(&self) -> bool {
        self.promoted || self.property_of_the_same_type
    }
}

/// The metadata of a source and target pair.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the keys of upstream's array"
)]
pub struct ClassMetadata {
    /// Whether the metadata of the properties is read from the target, as
    /// the source has none.
    pub read_metadata_from_target: bool,
    /// The mappings of the source class that lead to the target.
    pub class_mappings: Vec<Mapping>,
    /// When there are none: the mappings of the target class that describe
    /// the source.
    pub class_mappings_from_target: Vec<Mapping>,
    pub has_constructor: bool,
    /// The parameters of the target's constructor by name.
    pub constructor_parameters: Vec<(String, ConstructorParameterMetadata)>,
    pub required_constructor_parameters: usize,
    /// The names of the target's readonly properties.
    pub read_only_properties: Vec<String>,
}

impl ClassMetadata {
    /// The metadata as upstream's PHP array.
    pub fn to_value(&self) -> Value {
        let mut parameters = PhpArray::new();
        for (name, parameter) in &self.constructor_parameters {
            let mut values = PhpArray::new();
            values.insert("hasDefault", parameter.has_default.into());
            values.insert("default", parameter.default.clone());
            values.insert(
                "defaultCreatesObject",
                parameter.default_creates_object.into(),
            );
            values.insert("readOnly", parameter.read_only.into());
            values.insert("variadic", parameter.variadic.into());
            values.insert("promoted", parameter.promoted.into());
            values.insert(
                "propertyOfTheSameType",
                parameter.property_of_the_same_type.into(),
            );
            values.insert("class", text_value(parameter.class.as_deref()));
            parameters.insert(name.as_str(), values.into());
        }
        let mut read_only = PhpArray::new();
        for name in &self.read_only_properties {
            read_only.insert(name.as_str(), true.into());
        }
        let mut values = PhpArray::new();
        values.insert(
            "readMetadataFromTarget",
            self.read_metadata_from_target.into(),
        );
        values.insert(
            "classMappings",
            list(&self.class_mappings, Mapping::to_value),
        );
        values.insert(
            "classMappingsFromTarget",
            list(&self.class_mappings_from_target, Mapping::to_value),
        );
        values.insert("hasConstructor", self.has_constructor.into());
        values.insert("constructorParameters", parameters.into());
        values.insert(
            "requiredConstructorParameters",
            Value::Int(i64::try_from(self.required_constructor_parameters).unwrap_or(i64::MAX)),
        );
        values.insert("readOnlyProperties", read_only.into());
        Value::Array(values)
    }

    /// The metadata an array of [`Self::to_value`] holds.
    pub fn from_value(value: &Value) -> Option<Self> {
        let values = value.as_array()?;
        let parameter = |value: &Value| {
            let values = value.as_array()?;
            Some(ConstructorParameterMetadata {
                has_default: flag(values, "hasDefault")?,
                default: values.get(&"default".into())?.clone(),
                default_creates_object: flag(values, "defaultCreatesObject").unwrap_or(false),
                read_only: flag(values, "readOnly")?,
                variadic: flag(values, "variadic").unwrap_or(false),
                promoted: flag(values, "promoted").unwrap_or(false),
                property_of_the_same_type: flag(values, "propertyOfTheSameType").unwrap_or(false),
                class: text(values, "class").flatten(),
            })
        };
        Some(Self {
            read_metadata_from_target: flag(values, "readMetadataFromTarget")?,
            class_mappings: mappings_of(values, "classMappings")?,
            class_mappings_from_target: mappings_of(values, "classMappingsFromTarget")?,
            has_constructor: flag(values, "hasConstructor")?,
            constructor_parameters: text_keys(values, "constructorParameters")?
                .into_iter()
                .map(|(name, value)| Some((name, parameter(value)?)))
                .collect::<Option<_>>()?,
            required_constructor_parameters: usize::try_from(integer(
                values,
                "requiredConstructorParameters",
            )?)
            .ok()?,
            read_only_properties: text_keys(values, "readOnlyProperties")?
                .into_iter()
                .map(|(name, _)| name)
                .collect(),
        })
    }
}

/// `ClassMetadataFactoryInterface`.
pub trait ClassMetadataFactoryInterface: Send + Sync {
    /// `create($source, $target)`.
    ///
    /// # Errors
    ///
    /// What the metadata factory of the mapper throws.
    fn create(&self, source: &Object, target: &Object) -> Result<Arc<ClassMetadata>>;
}
