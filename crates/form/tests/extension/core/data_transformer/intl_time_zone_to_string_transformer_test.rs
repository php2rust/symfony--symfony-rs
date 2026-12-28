//! Port of Extension/Core/DataTransformer/IntlTimeZoneToStringTransformerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/IntlTimeZoneToStringTransformerTest.php

use php2rs_compatibility_tools::intl::IntlTimeZone;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::data_transformer_interface::DataTransformerInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::IntlTimeZoneToStringTransformer;
use php2rs_rustfony_form::intl_time_zone::intl_time_zone_value;

use crate::common::{assert_equals, assert_exception};

/// `IntlTimeZone::...('Europe/Amsterdam')`.
fn amsterdam() -> Value {
    let Ok(zone) = IntlTimeZone::create_time_zone("Europe/Amsterdam") else {
        panic!("no zone Europe/Amsterdam");
    };
    intl_time_zone_value(zone)
}

#[test]
fn testSingle() -> Result<(), Error> {
    let transformer = IntlTimeZoneToStringTransformer::default();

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
    let transformer = IntlTimeZoneToStringTransformer::new(true);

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
        IntlTimeZoneToStringTransformer::default().transform(&Value::Int(1)),
    );
}

#[test]
fn testUnknownTimezone() {
    assert_exception(
        "TransformationFailedException",
        IntlTimeZoneToStringTransformer::new(true)
            .reverse_transform(&Value::from(list!["Foo/Bar"])),
    );
}
