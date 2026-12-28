//! Port of Extension/Core/DataTransformer/DateTimeZoneToStringTransformerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/DateTimeZoneToStringTransformerTest.php

use php2rs_compatibility_tools::date::DateTimeZone;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::data_transformer_interface::DataTransformerInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::DateTimeZoneToStringTransformer;

use crate::common::{assert_equals, assert_exception};

/// `DateTimeZone::...('Europe/Amsterdam')`.
fn amsterdam() -> Value {
    let Ok(zone) = DateTimeZone::new("Europe/Amsterdam") else {
        panic!("no zone Europe/Amsterdam");
    };
    Value::new_object(zone)
}

#[test]
fn testSingle() -> Result<(), Error> {
    let transformer = DateTimeZoneToStringTransformer::default();

    assert!(matches!(transformer.transform(&Value::Null)?, Value::Null));
    assert!(matches!(
        transformer.reverse_transform(&Value::Null)?,
        Value::Null
    ));

    assert!(Value::from("Europe/Amsterdam").identical(&transformer.transform(&amsterdam())?));
    assert_equals(
        &amsterdam(),
        &transformer.reverse_transform(&Value::from("Europe/Amsterdam"))?,
    );
    Ok(())
}

#[test]
fn testMultiple() -> Result<(), Error> {
    let transformer = DateTimeZoneToStringTransformer::new(true);

    assert!(matches!(transformer.transform(&Value::Null)?, Value::Null));
    assert!(matches!(
        transformer.reverse_transform(&Value::Null)?,
        Value::Null
    ));

    assert!(
        Value::from(list!["Europe/Amsterdam"])
            .identical(&transformer.transform(&Value::from(PhpArray::list([amsterdam()])))?)
    );
    assert_equals(
        &Value::from(PhpArray::list([amsterdam()])),
        &transformer.reverse_transform(&Value::from(list!["Europe/Amsterdam"]))?,
    );
    Ok(())
}

#[test]
fn testInvalidTimezone() {
    assert_exception(
        "TransformationFailedException",
        DateTimeZoneToStringTransformer::default().transform(&Value::Int(1)),
    );
}

#[test]
fn testUnknownTimezone() {
    assert_exception(
        "TransformationFailedException",
        DateTimeZoneToStringTransformer::new(true)
            .reverse_transform(&Value::from(list!["Foo/Bar"])),
    );
}

#[test]
fn testTimezoneWithNullByte() {
    assert_exception(
        "TransformationFailedException",
        DateTimeZoneToStringTransformer::default()
            .reverse_transform(&Value::from("Europe/Amsterdam\0")),
    );
}
