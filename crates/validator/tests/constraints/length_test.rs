//! Port of LengthTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/LengthTest.php

use php2rs_rustfony_validator::constraints::Normalizer;
use php2rs_rustfony_validator::constraints::length::{CountUnit, Length, LengthOptions};
use php2rs_rustfony_validator::exception::Class;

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

#[test]
fn testAttributes() {
    use crate::common::{
        attached_data, default_groups, load_attributes, my_group, property_constraint,
    };

    let metadata = load_attributes("LengthDummy");

    let a: Length = property_constraint(&metadata, "a");
    assert_eq!(a.min, Some(42));
    assert_eq!(a.max, Some(42));

    let b: Length = property_constraint(&metadata, "b");
    assert_eq!(b.min, Some(1));
    assert_eq!(b.max, Some(4711));
    assert_eq!(b.min_message, "myMinMessage");
    assert_eq!(b.max_message, "myMaxMessage");
    assert_eq!(
        b.normalizer.as_ref().and_then(Normalizer::name),
        Some("trim")
    );
    assert_eq!(b.charset, "ISO-8859-15");
    assert_eq!(b.base.groups(), default_groups("LengthDummy"));

    let c: Length = property_constraint(&metadata, "c");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}
