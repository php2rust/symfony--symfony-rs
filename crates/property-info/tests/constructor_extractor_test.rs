//! Port of ConstructorExtractorTest.php.
//!
//! Upstream: symfony/property-info Tests/Extractor/ConstructorExtractorTest.php

use std::sync::Arc;

use php2rs_rustfony_property_info::extractor::ConstructorExtractor;
use php2rs_rustfony_property_info::{Context, PropertyTypeExtractor};
use symfony_type_info::{Exception, Type};

use crate::common::DummyExtractor;

fn extractor() -> ConstructorExtractor {
    ConstructorExtractor::new(vec![Arc::new(DummyExtractor)])
}

fn assert_type_extractor(_: &impl PropertyTypeExtractor) {}

#[test]
fn testInstanceOf() {
    assert_type_extractor(&extractor());
}

#[test]
fn testGetType() -> Result<(), Exception> {
    assert_eq!(
        Some(Type::string()),
        extractor().get_type("Foo", "bar", &Context::default())?
    );
    Ok(())
}

#[test]
fn testGetTypeIfNoExtractors() -> Result<(), Exception> {
    let extractor = ConstructorExtractor::new(Vec::new());
    assert_eq!(None, extractor.get_type("Foo", "bar", &Context::default())?);
    Ok(())
}
