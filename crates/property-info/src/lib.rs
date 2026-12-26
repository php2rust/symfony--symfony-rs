//! Port of the symfony/property-info component: the extractor
//! interfaces. [`PropertyReadInfo`] and [`PropertyWriteInfo`] say how to
//! read and write a property, and [`extractor::ReflectionExtractor`] finds
//! them, the property lists and the types from the class declarations.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info PropertyReadInfoExtractorInterface.php PropertyWriteInfoExtractorInterface.php PropertyListExtractorInterface.php PropertyTypeExtractorInterface.php PropertyAccessExtractorInterface.php PropertyInitializableExtractorInterface.php PropertyDescriptionExtractorInterface.php Extractor/ConstructorArgumentTypeExtractorInterface.php PropertyDocBlockExtractorInterface.php PropertyNameExtractorInterface.php

pub mod attribute;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod exception;
pub mod extractor;
mod property_info_cache_extractor;
mod property_info_extractor;
mod property_read_info;
mod property_write_info;
pub mod util;

use php_value::reflection::ClassInfo;
pub use property_info_cache_extractor::{PropertyInfoCacheExtractor, TypeValue};
pub use property_info_extractor::{PropertyInfoExtractor, PropertyInfoExtractorInterface};
pub use property_read_info::{PropertyReadInfo, ReadType};
pub use property_write_info::{PropertyWriteInfo, WriteType};
use symfony_type_info::{Exception, Type};

/// The `$context` options the extractors read; `None` is a key that is
/// not set.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Context {
    /// `enable_getter_setter_extraction`: also try the jQuery-style
    /// `name()` / `name($value)` methods.
    pub enable_getter_setter_extraction: Option<bool>,
    /// `enable_magic_methods_extraction`: the `ALLOW_MAGIC_*` flags.
    pub enable_magic_methods_extraction: Option<i64>,
    /// `enable_constructor_extraction`.
    pub enable_constructor_extraction: Option<bool>,
    /// `enable_adder_remover_extraction`.
    pub enable_adder_remover_extraction: Option<bool>,
    /// `serializer_groups` (SerializerExtractor): the groups, `null` for
    /// any group.
    pub serializer_groups: Option<php_value::Value>,
    /// `enable_default_groups` (SerializerExtractor): an attribute without
    /// groups is in the groups `Default` and the short name of its class.
    pub enable_default_groups: Option<bool>,
}

impl Context {
    /// The context as PHP's `$context` array: the keys that are set, in
    /// the order of the fields.
    pub fn to_php_array(&self) -> php_value::PhpArray {
        let mut array = php_value::PhpArray::new();
        if let Some(enabled) = self.enable_getter_setter_extraction {
            array.insert("enable_getter_setter_extraction", enabled.into());
        }
        if let Some(flags) = self.enable_magic_methods_extraction {
            array.insert(
                "enable_magic_methods_extraction",
                php_value::Value::Int(flags),
            );
        }
        if let Some(enabled) = self.enable_constructor_extraction {
            array.insert("enable_constructor_extraction", enabled.into());
        }
        if let Some(enabled) = self.enable_adder_remover_extraction {
            array.insert("enable_adder_remover_extraction", enabled.into());
        }
        if let Some(groups) = &self.serializer_groups {
            array.insert("serializer_groups", groups.clone());
        }
        if let Some(enabled) = self.enable_default_groups {
            array.insert("enable_default_groups", enabled.into());
        }
        array
    }
}

/// `PropertyReadInfoExtractorInterface`.
pub trait PropertyReadInfoExtractor: Send + Sync {
    /// How to read `property` of objects of `class`, or `None`.
    ///
    /// # Errors
    ///
    /// What the attributes of the class throw.
    fn get_read_info(
        &self,
        class: &ClassInfo,
        property: &str,
        context: &Context,
    ) -> Result<Option<PropertyReadInfo>, Exception>;
}

/// `PropertyWriteInfoExtractorInterface`.
pub trait PropertyWriteInfoExtractor: Send + Sync {
    /// How to write `property` of objects of `class`, or `None`.
    ///
    /// # Errors
    ///
    /// What the attributes of the class throw.
    fn get_write_info(
        &self,
        class: &ClassInfo,
        property: &str,
        context: &Context,
    ) -> Result<Option<PropertyWriteInfo>, Exception>;
}

/// `PropertyListExtractorInterface`.
pub trait PropertyListExtractor: Send + Sync {
    /// The properties of `class`, or `None` when unknown.
    ///
    /// # Errors
    ///
    /// What the attributes of the class throw.
    fn get_properties(
        &self,
        class: &str,
        context: &Context,
    ) -> Result<Option<Vec<String>>, Exception>;
}

/// `PropertyNameExtractorInterface`: extracts the name of the property for
/// the given accessor.
pub trait PropertyNameExtractor: Send + Sync {
    /// The property that `method` of `class` reads or writes, or `None`.
    ///
    /// # Errors
    ///
    /// What the attributes of the class throw.
    fn get_property_name(
        &self,
        class: &str,
        method: &str,
        context: &Context,
    ) -> Result<Option<String>, Exception>;
}

/// `PropertyTypeExtractorInterface`.
pub trait PropertyTypeExtractor: Send + Sync {
    /// The type of `property`, or `None` when unknown.
    ///
    /// # Errors
    ///
    /// What the type resolution throws.
    fn get_type(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Result<Option<Type>, Exception>;
}

/// `PropertyDescriptionExtractorInterface`.
pub trait PropertyDescriptionExtractor: Send + Sync {
    /// The short description of `property`.
    fn get_short_description(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Option<String>;

    /// The long description of `property`.
    fn get_long_description(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Option<String>;
}

/// `PropertyAccessExtractorInterface`.
pub trait PropertyAccessExtractor: Send + Sync {
    /// Whether `property` is readable, or `None` when unknown.
    ///
    /// # Errors
    ///
    /// What the attributes of the class throw.
    fn is_readable(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Result<Option<bool>, Exception>;

    /// Whether `property` is writable, or `None` when unknown.
    ///
    /// # Errors
    ///
    /// What the attributes of the class throw.
    fn is_writable(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Result<Option<bool>, Exception>;
}

/// `PropertyInitializableExtractorInterface`.
pub trait PropertyInitializableExtractor: Send + Sync {
    /// Whether `property` is set by the constructor, or `None` when
    /// unknown.
    fn is_initializable(&self, class: &str, property: &str, context: &Context) -> Option<bool>;
}

/// `PropertyDocBlockExtractorInterface`: extract a property's doc block.
///
/// A property's doc block may be located on a constructor promoted
/// argument, on the property or on a mutator for that property.
pub trait PropertyDocBlockExtractor: Send + Sync {
    /// The first available doc block of `property`, by this priority:
    /// the constructor promoted argument, the class property, a mutator
    /// method for that property; `None` when there is none.
    ///
    /// # Errors
    ///
    /// What reading the class's source file throws.
    fn get_doc_block(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<std::sync::Arc<reflection_docblock::DocBlock>>, Exception>;
}

/// `ConstructorArgumentTypeExtractorInterface`.
pub trait ConstructorArgumentTypeExtractor: Send + Sync {
    /// The type of the constructor argument named `property`.
    ///
    /// # Errors
    ///
    /// What the type resolution throws.
    fn get_type_from_constructor(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<Type>, Exception>;
}
