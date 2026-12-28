//! Port of AbstractPropertyInfoExtractorTest.php. The checks are
//! functions of the extractor, so `PropertyInfoCacheExtractorTest` runs
//! them on its own.
//!
//! Upstream: symfony/property-info Tests/AbstractPropertyInfoExtractorTest.php

use php2rs_rustfony_property_info::{
    Context, PropertyAccessExtractor, PropertyDescriptionExtractor, PropertyInfoExtractorInterface,
    PropertyInitializableExtractor, PropertyListExtractor, PropertyNameExtractor,
    PropertyTypeExtractor,
};
use symfony_type_info::{Exception, Type};

use crate::common::property_info_extractor;

/// `assertInstanceOf()` of the interfaces, checked when it compiles.
pub fn assert_interfaces<T>(_: &T)
where
    T: PropertyInfoExtractorInterface
        + PropertyTypeExtractor
        + PropertyDescriptionExtractor
        + PropertyAccessExtractor
        + PropertyNameExtractor
        + PropertyInitializableExtractor,
{
}

pub fn check_get_short_description(property_info: &impl PropertyDescriptionExtractor) {
    assert_eq!(
        Some("short".to_owned()),
        property_info.get_short_description("Foo", "bar", &Context::default())
    );
}

pub fn check_get_long_description(property_info: &impl PropertyDescriptionExtractor) {
    assert_eq!(
        Some("long".to_owned()),
        property_info.get_long_description("Foo", "bar", &Context::default())
    );
}

pub fn check_get_type(property_info: &impl PropertyTypeExtractor) -> Result<(), Exception> {
    assert_eq!(
        Some(Type::int()),
        property_info.get_type("Foo", "bar", &Context::default())?
    );
    Ok(())
}

pub fn check_is_readable(property_info: &impl PropertyAccessExtractor) -> Result<(), Exception> {
    assert_eq!(
        Some(true),
        property_info.is_readable("Foo", "bar", &Context::default())?
    );
    Ok(())
}

pub fn check_is_writable(property_info: &impl PropertyAccessExtractor) -> Result<(), Exception> {
    assert_eq!(
        Some(true),
        property_info.is_writable("Foo", "bar", &Context::default())?
    );
    Ok(())
}

pub fn check_get_properties(property_info: &impl PropertyListExtractor) -> Result<(), Exception> {
    assert_eq!(
        Some(vec!["a".to_owned(), "b".to_owned()]),
        property_info.get_properties("Foo", &Context::default())?
    );
    Ok(())
}

pub fn check_get_property(property_info: &impl PropertyNameExtractor) -> Result<(), Exception> {
    assert_eq!(
        Some("property".to_owned()),
        property_info.get_property_name("Foo", "getBar", &Context::default())?
    );
    Ok(())
}

pub fn check_is_initializable(property_info: &impl PropertyInitializableExtractor) {
    assert_eq!(
        Some(true),
        property_info.is_initializable("Foo", "bar", &Context::default())
    );
}

#[test]
fn testInstanceOf() {
    assert_interfaces(&property_info_extractor());
}

#[test]
fn testGetShortDescription() {
    check_get_short_description(&property_info_extractor());
}

#[test]
fn testGetLongDescription() {
    check_get_long_description(&property_info_extractor());
}

#[test]
fn testGetType() -> Result<(), Exception> {
    check_get_type(&property_info_extractor())
}

#[test]
fn testIsReadable() -> Result<(), Exception> {
    check_is_readable(&property_info_extractor())
}

#[test]
fn testIsWritable() -> Result<(), Exception> {
    check_is_writable(&property_info_extractor())
}

#[test]
fn testGetProperties() -> Result<(), Exception> {
    check_get_properties(&property_info_extractor())
}

#[test]
fn testGetProperty() -> Result<(), Exception> {
    check_get_property(&property_info_extractor())
}

#[test]
fn testIsInitializable() {
    check_is_initializable(&property_info_extractor());
}
