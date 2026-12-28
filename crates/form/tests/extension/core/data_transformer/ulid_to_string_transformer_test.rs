//! Port of Extension/Core/DataTransformer/UlidToStringTransformerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/UlidToStringTransformerTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::data_transformer_interface::DataTransformerInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::UlidToStringTransformer;
use symfony_uid::Ulid;
use symfony_uid::value::{Uid, UidValue};

use crate::common::{assert_equals, assert_exception};

/// `new Ulid($ulid)`.
fn ulid(ulid: &str) -> Value {
    let Ok(ulid) = Ulid::new(Some(ulid.as_bytes())) else {
        panic!("{ulid} is a ULID");
    };
    UidValue::value(Uid::Ulid(ulid))
}

/// `provideValidUlid()`: `[string, new Ulid(...)]`.
fn provide_valid_ulid() -> [(&'static str, Value); 1] {
    [(
        "01D85PP1982GF6KTVFHQ7W78FB",
        ulid("01d85pp1982gf6ktvfhq7w78fb"),
    )]
}

#[test]
fn testTransform() -> Result<(), Error> {
    for (output, input) in provide_valid_ulid() {
        let transformer = UlidToStringTransformer;

        // `$input = new Ulid($input)`: a copy of the given one.
        assert_equals(&Value::from(output), &transformer.transform(&input)?);
    }
    Ok(())
}

#[test]
fn testTransformEmpty() -> Result<(), Error> {
    let transformer = UlidToStringTransformer;

    assert!(matches!(transformer.transform(&Value::Null)?, Value::Null));
    Ok(())
}

#[test]
fn testTransformExpectsUlid() {
    let transformer = UlidToStringTransformer;

    assert_exception(
        "TransformationFailedException",
        transformer.transform(&Value::from("1234")),
    );
}

#[test]
fn testReverseTransform() -> Result<(), Error> {
    for (input, output) in provide_valid_ulid() {
        let reverse_transformer = UlidToStringTransformer;

        assert_equals(
            &output,
            &reverse_transformer.reverse_transform(&Value::from(input))?,
        );
    }
    Ok(())
}

#[test]
fn testReverseTransformEmpty() -> Result<(), Error> {
    let reverse_transformer = UlidToStringTransformer;

    assert!(matches!(
        reverse_transformer.reverse_transform(&Value::from(""))?,
        Value::Null
    ));
    Ok(())
}

#[test]
fn testReverseTransformExpectsString() {
    let reverse_transformer = UlidToStringTransformer;

    assert_exception(
        "TransformationFailedException",
        reverse_transformer.reverse_transform(&Value::from(1234)),
    );
}

#[test]
fn testReverseTransformExpectsValidUlidString() {
    let reverse_transformer = UlidToStringTransformer;

    assert_exception(
        "TransformationFailedException",
        reverse_transformer.reverse_transform(&Value::from("1234")),
    );
}
