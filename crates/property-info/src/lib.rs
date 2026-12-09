//! Port of the symfony/property-info component: the part that
//! `symfony/property-access` uses. [`PropertyReadInfo`] and
//! [`PropertyWriteInfo`] say how to read and write a property, and
//! [`extractor::ReflectionExtractor`] finds them from a class description
//! ([`php_value::reflection::ClassInfo`], PHP's `ReflectionClass`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info PropertyReadInfoExtractorInterface.php PropertyWriteInfoExtractorInterface.php

pub mod extractor;
mod property_read_info;
mod property_write_info;

use php_value::reflection::ClassInfo;
pub use property_read_info::{PropertyReadInfo, ReadType};
pub use property_write_info::{PropertyWriteInfo, WriteType};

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
