//! Port of GetterMetadataTest.php.
//!
//! Upstream: symfony/validator Tests/Mapping/GetterMetadataTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::exception::Class;
use php2rs_rustfony_validator::mapping::member_metadata::MemberMetadata;

use crate::class_def::{declare_fixtures, entity, fixture};
use crate::common::TestResult;

fn class_name() -> String {
    fixture("NestedAttribute\\Entity")
}

#[test]
fn testInvalidPropertyName() {
    declare_fixtures();
    let result = MemberMetadata::getter(&class_name(), "foobar", None);
    assert!(matches!(result, Err(e) if e.class == Class::Validator));
}

#[test]
fn testGetPropertyValueFromPublicGetter() -> TestResult {
    let entity = entity().value(&[Value::string("foobar")])?;
    let metadata = MemberMetadata::getter(&class_name(), "internal", None)?;

    assert_eq!(
        metadata.get_property_value(&entity)?,
        Value::string("foobar from getter")
    );
    Ok(())
}

#[test]
fn testGetPropertyValueFromOverriddenPublicGetter() -> TestResult {
    let entity = entity().value(&[])?;
    let metadata = MemberMetadata::getter(&class_name(), "data", None)?;

    assert_eq!(
        metadata.get_property_value(&entity)?,
        Value::string("Overridden data")
    );
    Ok(())
}

#[test]
fn testGetPropertyValueFromIsser() -> TestResult {
    let entity = entity().value(&[])?;
    let metadata = MemberMetadata::getter(&class_name(), "valid", Some("isValid"))?;

    assert_eq!(
        metadata.get_property_value(&entity)?,
        Value::string("valid")
    );
    Ok(())
}

#[test]
fn testGetPropertyValueFromHasser() -> TestResult {
    let entity = entity().value(&[])?;
    let metadata = MemberMetadata::getter(&class_name(), "permissions", None)?;

    assert_eq!(
        metadata.get_property_value(&entity)?,
        Value::string("permissions")
    );
    Ok(())
}

#[test]
fn testUndefinedMethodNameThrowsException() {
    declare_fixtures();
    let result = MemberMetadata::getter(&class_name(), "lastName", Some("hasLastName"));
    assert!(matches!(
        result,
        Err(e) if e.class == Class::Validator
            && e.message == "The \"hasLastName()\" method does not exist in class \"Symfony\\Component\\Validator\\Tests\\Fixtures\\NestedAttribute\\Entity\"."
    ));
}
