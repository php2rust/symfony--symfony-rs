//! Port of PropertyInfoCacheExtractorTest.php: the checks of
//! `AbstractPropertyInfoExtractorTest`, twice each, through the cache.
//!
//! Upstream: symfony/property-info Tests/PropertyInfoCacheExtractorTest.php

use php2rs_rustfony_property_info::{PropertyInfoCacheExtractor, PropertyInfoExtractor};
use symfony_cache::ArrayAdapter;
use symfony_type_info::Exception;

use crate::abstract_property_info_extractor_test::{
    assert_interfaces, check_get_long_description, check_get_properties, check_get_property,
    check_get_short_description, check_get_type, check_is_initializable, check_is_readable,
    check_is_writable,
};
use crate::common::property_info_extractor;

fn property_info() -> PropertyInfoCacheExtractor<PropertyInfoExtractor, ArrayAdapter> {
    PropertyInfoCacheExtractor::new(property_info_extractor(), ArrayAdapter::default())
}

#[test]
fn testInstanceOf() {
    assert_interfaces(&property_info());
}

#[test]
fn testGetShortDescription() {
    let property_info = property_info();
    check_get_short_description(&property_info);
    check_get_short_description(&property_info);
}

#[test]
fn testGetLongDescription() {
    let property_info = property_info();
    check_get_long_description(&property_info);
    check_get_long_description(&property_info);
}

#[test]
fn testGetType() -> Result<(), Exception> {
    let property_info = property_info();
    check_get_type(&property_info)?;
    check_get_type(&property_info)
}

#[test]
fn testIsReadable() -> Result<(), Exception> {
    let property_info = property_info();
    check_is_readable(&property_info)?;
    check_is_readable(&property_info)
}

#[test]
fn testIsWritable() -> Result<(), Exception> {
    let property_info = property_info();
    check_is_writable(&property_info)?;
    check_is_writable(&property_info)
}

#[test]
fn testGetProperties() -> Result<(), Exception> {
    let property_info = property_info();
    check_get_properties(&property_info)?;
    check_get_properties(&property_info)
}

#[test]
fn testGetProperty() -> Result<(), Exception> {
    let property_info = property_info();
    check_get_property(&property_info)?;
    check_get_property(&property_info)
}

#[test]
fn testIsInitializable() {
    let property_info = property_info();
    check_is_initializable(&property_info);
    check_is_initializable(&property_info);
}
