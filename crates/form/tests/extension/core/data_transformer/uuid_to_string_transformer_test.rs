//! Port of Extension/Core/DataTransformer/UuidToStringTransformerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/UuidToStringTransformerTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::data_transformer_interface::DataTransformerInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::UuidToStringTransformer;
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{AbstractUid, Uuid, UuidClass};

use crate::common::{assert_equals, assert_exception};

const UUID: &str = "123e4567-e89b-12d3-a456-426655440000";

/// `new UuidV1(UUID)`.
fn uuid_v1() -> Value {
    let Ok(uuid) = Uuid::new_of(UuidClass::V1, Some(UUID)) else {
        panic!("{UUID} is a UuidV1");
    };
    UidValue::value(Uid::Uuid(uuid))
}

#[test]
fn testTransform() -> Result<(), Error> {
    let transformer = UuidToStringTransformer;

    assert_equals(&Value::from(UUID), &transformer.transform(&uuid_v1())?);
    Ok(())
}

#[test]
fn testTransformEmpty() -> Result<(), Error> {
    let transformer = UuidToStringTransformer;

    assert!(matches!(transformer.transform(&Value::Null)?, Value::Null));
    Ok(())
}

#[test]
fn testTransformExpectsUuid() {
    let transformer = UuidToStringTransformer;

    assert_exception(
        "TransformationFailedException",
        transformer.transform(&Value::from("1234")),
    );
}

#[test]
fn testReverseTransform() -> Result<(), Error> {
    let transformer = UuidToStringTransformer;

    assert_equals(
        &uuid_v1(),
        &transformer.reverse_transform(&Value::from(UUID))?,
    );
    Ok(())
}

#[test]
fn testReverseTransformEmpty() -> Result<(), Error> {
    let reverse_transformer = UuidToStringTransformer;

    assert!(matches!(
        reverse_transformer.reverse_transform(&Value::from(""))?,
        Value::Null
    ));
    Ok(())
}

#[test]
fn testReverseTransformExpectsString() {
    let reverse_transformer = UuidToStringTransformer;
    let Ok(uuid) = Uuid::from_string(UUID.as_bytes()) else {
        panic!("{UUID} is a UUID");
    };

    assert_exception(
        "TransformationFailedException",
        reverse_transformer.reverse_transform(&Value::from(uuid.to_base32())),
    );
}

#[test]
fn testReverseTransformExpectsValidUuidString() {
    let reverse_transformer = UuidToStringTransformer;

    assert_exception(
        "TransformationFailedException",
        reverse_transformer.reverse_transform(&Value::from("1234")),
    );
}
