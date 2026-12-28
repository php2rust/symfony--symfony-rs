//! Port of UuidValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/UuidValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::Normalizer;
use php2rs_rustfony_validator::constraints::not_null::NotNull;
use php2rs_rustfony_validator::constraints::uuid::{Uuid, UuidOptions, UuidValidator};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(UuidValidator))
}

/// `new Uuid(...)`, then `$constraint->versions = $versions` when the
/// provider gives versions.
fn uuid(options: UuidOptions, versions: Option<&[i64]>) -> Uuid {
    let mut constraint = Uuid::new(options);
    if let Some(versions) = versions {
        constraint.versions = versions.to_vec();
    }
    constraint
}

fn assert_valid(value: &str, constraint: &Uuid) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(value), constraint)?;
    test.assert_no_violation();
    Ok(())
}

fn assert_invalid(value: &str, constraint: &Uuid, message: &str, code: &str) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(value), constraint)?;
    test.build_violation(message)
        .set_parameter("{{ value }}", format!("\"{value}\"").as_str())
        .set_code(code)
        .assert_raised();
    Ok(())
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &Uuid::new(UuidOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    assert_valid("", &Uuid::new(UuidOptions::default()))
}

/// The stub constraint is any constraint that is not a `Uuid`.
#[test]
fn testExpectsUuidConstraintCompatibleType() {
    let mut test = test_case();
    let result = test.validate(
        &Value::from("216fff40-98d9-11e3-a5e2-0800200c9a66"),
        &NotNull::default_constraint(),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedType)
    ));
}

#[test]
fn testExpectsStringCompatibleType() {
    let mut test = test_case();
    let result = test.validate(
        &Value::new_object(StdClass::from_array(PhpArray::new())),
        &Uuid::new(UuidOptions::default()),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
    ));
}

/// `getValidStrictUuids()`.
const VALID_STRICT_UUIDS: [(&str, Option<&[i64]>); 7] = [
    // Version 1 UUID in lowercase
    ("216fff40-98d9-11e3-a5e2-0800200c9a66", None),
    (
        "216fff40-98d9-11e3-a5e2-0800200c9a66",
        Some(&[Uuid::V1_MAC]),
    ),
    // Version 4 UUID in lowercase
    ("456daefb-5aa6-41b5-8dbc-068b05a8b201", None),
    (
        "456daEFb-5AA6-41B5-8DBC-068B05A8B201",
        Some(&[Uuid::V4_RANDOM]),
    ),
    (
        "1eb01932-4c0b-6570-aa34-d179cdf481ae",
        Some(&[Uuid::V6_SORTABLE]),
    ),
    (
        "216fff40-98d9-71e3-a5e2-0800200c9a66",
        Some(&[Uuid::V7_MONOTONIC]),
    ),
    (
        "216fff40-98d9-81e3-a5e2-0800200c9a66",
        Some(&[Uuid::V8_CUSTOM]),
    ),
];

#[test]
fn testValidStrictUuids() -> Result<(), Error> {
    for (value, versions) in VALID_STRICT_UUIDS {
        assert_valid(value, &uuid(UuidOptions::default(), versions))?;
    }
    Ok(())
}

/// `getValidStrictUuidsWithWhitespaces()`.
const VALID_STRICT_UUIDS_WITH_WHITESPACES: [(&str, Option<&[i64]>); 6] = [
    // Version 1 UUID in lowercase
    ("\x20216fff40-98d9-11e3-a5e2-0800200c9a66", None),
    (
        "\x09\x09216fff40-98d9-11e3-a5e2-0800200c9a66",
        Some(&[Uuid::V1_MAC]),
    ),
    // Version 1 UUID in UPPERCASE
    ("216FFF40-98D9-11E3-A5E2-0800200C9A66\x0A", None),
    // Version 4 UUID in lowercase
    ("456daefb-5aa6-41b5-8dbc-068b05a8b201\x0D\x0D", None),
    // Version 4 UUID in mixed case
    ("\x00456daEFb-5AA6-41B5-8DBC-068B05A8B201\x00", None),
    (
        "\x0B\x0B456daEFb-5AA6-41B5-8DBC-068B05A8B201\x0B\x0B",
        Some(&[Uuid::V4_RANDOM]),
    ),
];

fn trim() -> UuidOptions {
    UuidOptions {
        normalizer: Some(Normalizer::trim()),
        ..UuidOptions::default()
    }
}

#[test]
fn testValidStrictUuidsWithWhitespaces() -> Result<(), Error> {
    for (value, versions) in VALID_STRICT_UUIDS_WITH_WHITESPACES {
        assert_valid(value, &uuid(trim(), versions))?;
    }
    Ok(())
}

#[test]
fn testValidStrictUuidWithWhitespacesNamed() -> Result<(), Error> {
    assert_valid(
        "\x09\x09216fff40-98d9-11e3-a5e2-0800200c9a66",
        &Uuid::new(UuidOptions {
            versions: Some(vec![Uuid::V1_MAC]),
            ..trim()
        }),
    )
}

/// `getInvalidStrictUuids()`.
const INVALID_STRICT_UUIDS: [(&str, &str, Option<&[i64]>); 35] = [
    (
        "216fff40-98d9-11e3-a5e2_0800200c9a66",
        Uuid::INVALID_CHARACTERS_ERROR,
        None,
    ),
    (
        "216gff40-98d9-11e3-a5e2-0800200c9a66",
        Uuid::INVALID_CHARACTERS_ERROR,
        None,
    ),
    (
        "216Gff40-98d9-11e3-a5e2-0800200c9a66",
        Uuid::INVALID_CHARACTERS_ERROR,
        None,
    ),
    (
        "216fff40-98d9-11e3-a5e-20800200c9a66",
        Uuid::INVALID_HYPHEN_PLACEMENT_ERROR,
        None,
    ),
    (
        "216f-ff40-98d9-11e3-a5e2-0800200c9a66",
        Uuid::INVALID_HYPHEN_PLACEMENT_ERROR,
        None,
    ),
    (
        "216fff40-98d9-11e3-a5e2-0800-200c9a66",
        Uuid::INVALID_HYPHEN_PLACEMENT_ERROR,
        None,
    ),
    (
        "216fff40-98d9-11e3-a5e2-0800200c-9a66",
        Uuid::INVALID_HYPHEN_PLACEMENT_ERROR,
        None,
    ),
    (
        "216fff40-98d9-11e3-a5e20800200c9a66",
        Uuid::INVALID_HYPHEN_PLACEMENT_ERROR,
        None,
    ),
    (
        "216fff4098d911e3a5e20800200c9a66",
        Uuid::INVALID_HYPHEN_PLACEMENT_ERROR,
        None,
    ),
    (
        "216fff40-98d9-11e3-a5e2-0800200c9a6",
        Uuid::TOO_SHORT_ERROR,
        None,
    ),
    (
        "216fff40-98d9-11e3-a5e2-0800200c9a666",
        Uuid::TOO_LONG_ERROR,
        None,
    ),
    (
        "216fff40-98d9-01e3-a5e2-0800200c9a66",
        Uuid::INVALID_VERSION_ERROR,
        None,
    ),
    (
        "216fff40-98d9-91e3-a5e2-0800200c9a66",
        Uuid::INVALID_VERSION_ERROR,
        None,
    ),
    (
        "216fff40-98d9-a1e3-a5e2-0800200c9a66",
        Uuid::INVALID_VERSION_ERROR,
        None,
    ),
    (
        "216fff40-98d9-b1e3-a5e2-0800200c9a66",
        Uuid::INVALID_VERSION_ERROR,
        None,
    ),
    (
        "216fff40-98d9-c1e3-a5e2-0800200c9a66",
        Uuid::INVALID_VERSION_ERROR,
        None,
    ),
    (
        "216fff40-98d9-d1e3-a5e2-0800200c9a66",
        Uuid::INVALID_VERSION_ERROR,
        None,
    ),
    (
        "216fff40-98d9-e1e3-a5e2-0800200c9a66",
        Uuid::INVALID_VERSION_ERROR,
        None,
    ),
    (
        "216fff40-98d9-f1e3-a5e2-0800200c9a66",
        Uuid::INVALID_VERSION_ERROR,
        None,
    ),
    (
        "216fff40-98d9-11e3-a5e2-0800200c9a66",
        Uuid::INVALID_VERSION_ERROR,
        Some(&[Uuid::V2_DCE, Uuid::V3_MD5, Uuid::V4_RANDOM, Uuid::V5_SHA1]),
    ),
    (
        "216fff40-98d9-21e3-a5e2-0800200c9a66",
        Uuid::INVALID_VERSION_ERROR,
        Some(&[Uuid::V1_MAC, Uuid::V3_MD5, Uuid::V4_RANDOM, Uuid::V5_SHA1]),
    ),
    (
        "216fff40-98d9-11e3-05e2-0800200c9a66",
        Uuid::INVALID_VARIANT_ERROR,
        None,
    ),
    (
        "216fff40-98d9-11e3-15e2-0800200c9a66",
        Uuid::INVALID_VARIANT_ERROR,
        None,
    ),
    (
        "216fff40-98d9-11e3-25e2-0800200c9a66",
        Uuid::INVALID_VARIANT_ERROR,
        None,
    ),
    (
        "216fff40-98d9-11e3-35e2-0800200c9a66",
        Uuid::INVALID_VARIANT_ERROR,
        None,
    ),
    (
        "216fff40-98d9-11e3-45e2-0800200c9a66",
        Uuid::INVALID_VARIANT_ERROR,
        None,
    ),
    (
        "216fff40-98d9-11e3-55e2-0800200c9a66",
        Uuid::INVALID_VARIANT_ERROR,
        None,
    ),
    (
        "216fff40-98d9-11e3-65e2-0800200c9a66",
        Uuid::INVALID_VARIANT_ERROR,
        None,
    ),
    (
        "216fff40-98d9-11e3-75e2-0800200c9a66",
        Uuid::INVALID_VARIANT_ERROR,
        None,
    ),
    (
        "216fff40-98d9-11e3-c5e2-0800200c9a66",
        Uuid::INVALID_VARIANT_ERROR,
        None,
    ),
    (
        "216fff40-98d9-11e3-d5e2-0800200c9a66",
        Uuid::INVALID_VARIANT_ERROR,
        None,
    ),
    (
        "216fff40-98d9-11e3-e5e2-0800200c9a66",
        Uuid::INVALID_VARIANT_ERROR,
        None,
    ),
    (
        "216fff40-98d9-11e3-f5e2-0800200c9a66",
        Uuid::INVALID_VARIANT_ERROR,
        None,
    ),
    (
        "{216fff40-98d9-11e3-a5e2-0800200c9a66}",
        Uuid::INVALID_CHARACTERS_ERROR,
        None,
    ),
    (
        "[216fff40-98d9-11e3-a5e2-0800200c9a66]",
        Uuid::INVALID_CHARACTERS_ERROR,
        None,
    ),
];

#[test]
fn testInvalidStrictUuids() -> Result<(), Error> {
    for (value, code, versions) in INVALID_STRICT_UUIDS {
        let constraint = uuid(
            UuidOptions {
                message: Some("testMessage".to_owned()),
                ..UuidOptions::default()
            },
            versions,
        );
        assert_invalid(value, &constraint, "testMessage", code)?;
    }
    Ok(())
}

/// `getValidNonStrictUuids()`.
const VALID_NON_STRICT_UUIDS: [&str; 9] = [
    "216fff40-98d9-11e3-a5e2-0800200c9a66",
    "216FFF40-98D9-11E3-A5E2-0800200C9A66",
    "456daefb-5aa6-41b5-8dbc-068b05a8b201",
    "456DAEFb-5AA6-41B5-8DBC-068b05a8B201",
    "216f-ff40-98d9-11e3-a5e2-0800-200c-9a66",
    "216fff40-98d911e3-a5e20800-200c9a66",
    "216fff4098d911e3a5e20800200c9a66",
    "{216fff40-98d9-11e3-a5e2-0800200c9a66}",
    "[216fff40-98d9-11e3-a5e2-0800200c9a66]",
];

fn non_strict(message: Option<&str>) -> Uuid {
    Uuid::new(UuidOptions {
        strict: Some(false),
        message: message.map(str::to_owned),
        ..UuidOptions::default()
    })
}

#[test]
fn testValidNonStrictUuids() -> Result<(), Error> {
    for value in VALID_NON_STRICT_UUIDS {
        assert_valid(value, &non_strict(None))?;
    }
    Ok(())
}

/// `getInvalidNonStrictUuids()`.
const INVALID_NON_STRICT_UUIDS: [(&str, &str); 7] = [
    (
        "216fff40-98d9-11e3-a5e2_0800200c9a66",
        Uuid::INVALID_CHARACTERS_ERROR,
    ),
    (
        "216gff40-98d9-11e3-a5e2-0800200c9a66",
        Uuid::INVALID_CHARACTERS_ERROR,
    ),
    (
        "216Gff40-98d9-11e3-a5e2-0800200c9a66",
        Uuid::INVALID_CHARACTERS_ERROR,
    ),
    (
        "216fff40-98d9-11e3-a5e2_0800200c9a6",
        Uuid::INVALID_CHARACTERS_ERROR,
    ),
    (
        "216fff40-98d9-11e3-a5e-20800200c9a66",
        Uuid::INVALID_HYPHEN_PLACEMENT_ERROR,
    ),
    ("216fff40-98d9-11e3-a5e2-0800200c9a6", Uuid::TOO_SHORT_ERROR),
    (
        "216fff40-98d9-11e3-a5e2-0800200c9a666",
        Uuid::TOO_LONG_ERROR,
    ),
];

#[test]
fn testInvalidNonStrictUuids() -> Result<(), Error> {
    for (value, code) in INVALID_NON_STRICT_UUIDS {
        assert_invalid(value, &non_strict(Some("myMessage")), "myMessage", code)?;
    }
    Ok(())
}

#[test]
fn testInvalidNonStrictUuidNamed() -> Result<(), Error> {
    assert_invalid(
        "216fff40-98d9-11e3-a5e2_0800200c9a66",
        &non_strict(Some("myMessage")),
        "myMessage",
        Uuid::INVALID_CHARACTERS_ERROR,
    )
}

/// `getUuidForTimeBasedAssertions()`.
const UUID_FOR_TIME_BASED_ASSERTIONS: [(&str, bool); 8] = [
    ("95ab107e-6fc2-11ed-9d6b-01bfd6e71dbd", true),
    ("216fff40-98d9-21e3-a5e2-0800200c9a66", false),
    ("5d5b5ae1-5857-3531-9431-e8ac73c3e61d", false),
    ("ba6479dd-a5ea-403c-96ae-5964d0582e81", false),
    ("fc1cc19d-cb3c-5f6a-a0f6-706424f68e3a", false),
    ("1ed6fc29-5ab1-6b6e-8aad-cfa821180d14", true),
    ("0184c292-b133-7e10-a3b4-d49c1ab49b2a", true),
    ("00112233-4455-8677-8899-aabbccddeeff", false),
];

#[test]
fn testTimeBasedUuid() -> Result<(), Error> {
    for (uid, expected_time_based) in UUID_FOR_TIME_BASED_ASSERTIONS {
        let constraint = Uuid::new(UuidOptions {
            versions: Some(Uuid::TIME_BASED_VERSIONS.to_vec()),
            ..UuidOptions::default()
        });
        if expected_time_based {
            assert_valid(uid, &constraint)?;
        } else {
            assert_invalid(
                uid,
                &constraint,
                "This is not a valid UUID.",
                Uuid::INVALID_TIME_BASED_VERSION_ERROR,
            )?;
        }
    }
    Ok(())
}

#[test]
fn testAcceptsSingleIntegerAsVersion() -> Result<(), Error> {
    assert_valid(
        "0184c292-b133-7e10-a3b4-d49c1ab49b2a",
        &Uuid::new(UuidOptions {
            versions: Some(vec![7]),
            ..UuidOptions::default()
        }),
    )
}
