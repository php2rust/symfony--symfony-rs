//! Port of LengthTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/LengthTest.php

use symfony_validator::constraints::Normalizer;
use symfony_validator::constraints::length::{CountUnit, Length, LengthOptions};
use symfony_validator::exception::Class;

use crate::common::TestResult;

#[test]
fn testNormalizerCanBeSet() -> TestResult {
    let trim = Normalizer::trim();
    let length = Length::new(LengthOptions {
        min: Some(0),
        max: Some(10),
        normalizer: Some(trim.clone()),
        ..LengthOptions::default()
    })?;

    assert_eq!(length.normalizer, Some(trim));
    Ok(())
}

#[test]
fn testDefaultCountUnitIsUsed() -> TestResult {
    let length = Length::new(LengthOptions {
        min: Some(0),
        max: Some(10),
        ..LengthOptions::default()
    })?;

    assert_eq!(length.count_unit.as_str(), "codepoints");
    Ok(())
}

#[test]
fn testNonDefaultCountUnitCanBeSet() -> TestResult {
    let length = Length::new(LengthOptions {
        min: Some(0),
        max: Some(10),
        count_unit: Some(CountUnit::Graphemes),
        ..LengthOptions::default()
    })?;

    assert_eq!(length.count_unit.as_str(), "graphemes");
    Ok(())
}

#[test]
fn testInvalidCountUnitThrowsException() {
    let Err(error) = CountUnit::from_name("nonExistentCountUnit") else {
        panic!("expected InvalidArgumentException");
    };

    assert!(matches!(error.class, Class::InvalidArgument));
    assert_eq!(
        error.message,
        format!(
            "The \"countUnit\" option must be one of the \"{}\"::COUNT_* constants (\"nonExistentCountUnit\" given).",
            Length::CLASS
        )
    );
}

#[test]
fn testConstraintDefaultOption() -> TestResult {
    let constraint = Length::new(LengthOptions {
        exactly: Some(5),
        ..LengthOptions::default()
    })?;

    assert_eq!(constraint.min, Some(5));
    assert_eq!(constraint.max, Some(5));
    Ok(())
}

#[test]
fn testConstraintAttributeDefaultOption() -> TestResult {
    let constraint = Length::new(LengthOptions {
        exactly: Some(5),
        exact_message: Some("message".to_owned()),
        ..LengthOptions::default()
    })?;

    assert_eq!(constraint.min, Some(5));
    assert_eq!(constraint.max, Some(5));
    assert_eq!(constraint.exact_message, "message");
    Ok(())
}
