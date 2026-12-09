//! Port of the symfony/property-info component: the extractor
//! interfaces. [`PropertyReadInfo`] and [`PropertyWriteInfo`] say how to
//! read and write a property, and [`extractor::ReflectionExtractor`] finds
//! them, the property lists and the types from the class declarations.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info PropertyReadInfoExtractorInterface.php PropertyWriteInfoExtractorInterface.php PropertyListExtractorInterface.php PropertyTypeExtractorInterface.php PropertyAccessExtractorInterface.php PropertyInitializableExtractorInterface.php PropertyDescriptionExtractorInterface.php Extractor/ConstructorArgumentTypeExtractorInterface.php

pub mod extractor;
mod property_read_info;
mod property_write_info;

use php_value::reflection::ClassInfo;
pub use property_read_info::{PropertyReadInfo, ReadType};
pub use property_write_info::{PropertyWriteInfo, WriteType};
use symfony_type_info::{Exception, Type};

/// The `$context` options of `getReadInfo()` and `getWriteInfo()`; `None`
/// is a key that is not set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_field_names,
    reason = "the fields keep the names of upstream's context keys"
)]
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
}

/// `PropertyReadInfoExtractorInterface`.
pub trait PropertyReadInfoExtractor: Send + Sync {
    /// How to read `property` of objects of `class`, or `None`.
    fn get_read_info(
        &self,
        class: &ClassInfo,
        property: &str,
        context: &Context,
    ) -> Option<PropertyReadInfo>;
}

/// `PropertyWriteInfoExtractorInterface`.
pub trait PropertyWriteInfoExtractor: Send + Sync {
    /// How to write `property` of objects of `class`, or `None`.
    fn get_write_info(
        &self,
        class: &ClassInfo,
        property: &str,
        context: &Context,
    ) -> Option<PropertyWriteInfo>;
}

/// `PropertyListExtractorInterface`.
pub trait PropertyListExtractor: Send + Sync {
    /// The properties of `class`, or `None` when unknown.
    fn get_properties(&self, class: &str, context: &Context) -> Option<Vec<String>>;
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
    fn is_readable(&self, class: &str, property: &str, context: &Context) -> Option<bool>;

    /// Whether `property` is writable, or `None` when unknown.
    fn is_writable(&self, class: &str, property: &str, context: &Context) -> Option<bool>;
}

/// `PropertyInitializableExtractorInterface`.
pub trait PropertyInitializableExtractor: Send + Sync {
    /// Whether `property` is set by the constructor, or `None` when
    /// unknown.
    fn is_initializable(&self, class: &str, property: &str, context: &Context) -> Option<bool>;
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
