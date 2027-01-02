//! Port of ConstraintTest.php.
//!
//! Upstream: symfony/validator Tests/ConstraintTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraint::{Constraint, Target, Targets, get_error_name};
use php2rs_rustfony_validator::constraints::audio::{Audio, AudioOptions};
use php2rs_rustfony_validator::constraints::bic::{Bic, BicOptions};
use php2rs_rustfony_validator::constraints::file::File;
use php2rs_rustfony_validator::constraints::image::{Image, ImageOptions};
use php2rs_rustfony_validator::constraints::no_suspicious_characters::{
    NoSuspiciousCharacters, NoSuspiciousCharactersOptions,
};
use php2rs_rustfony_validator::constraints::regex::{Regex, RegexOptions};
use php2rs_rustfony_validator::constraints::uuid::{Uuid, UuidOptions};
use php2rs_rustfony_validator::constraints::video::{Video, VideoOptions};
use php2rs_rustfony_validator::exception::Class;
use php2rs_rustfony_validator::mapping::serialization::{
    serialize_constraint, unserialize_constraint,
};
use rstest::rstest;

use crate::class_def::declare_fixtures;
use crate::common::{TestResult, shared};
use crate::fixtures::{ClassConstraint, ConstraintA};
use crate::mapping::serialization_test::recorded;

/// `new ConstraintA('foo', 'bar', $groups)`.
fn foo_bar(groups: Option<&[&str]>) -> ConstraintRef {
    declare_fixtures();
    shared(ConstraintA::new(
        Value::from("foo"),
        Value::from("bar"),
        groups.map(|groups| groups.iter().map(|g| (*g).to_owned()).collect()),
    ))
}

/// `unserialize(serialize($constraint))`, the serialized form checked
/// against PHP's (`scripts/record.sh validator-serialize`).
fn round_trip(
    constraint: &ConstraintRef,
    case: &str,
) -> Result<ConstraintA, php2rs_rustfony_validator::Error> {
    let serialized = serialize_constraint(constraint)?;
    assert_eq!(serialized.as_bytes(), recorded(case));
    let restored = unserialize_constraint(serialized.as_bytes())?;
    Ok(restored
        .downcast_ref::<ConstraintA>()
        .cloned()
        .unwrap_or_else(|| panic!("a ConstraintA, got {}", restored.class())))
}

/// `$constraint` as a `ConstraintA`.
fn as_a(constraint: &ConstraintRef) -> ConstraintA {
    constraint
        .downcast_ref::<ConstraintA>()
        .cloned()
        .unwrap_or_else(|| panic!("a ConstraintA"))
}

#[test]
fn testAddDefaultGroupAddsGroup() {
    let constraint = ConstraintA::new(Value::Null, Value::Null, Some(vec!["Default".to_owned()]));
    constraint.add_implicit_group_name("Foo");
    assert_eq!(constraint.base.groups(), ["Default", "Foo"]);
}

#[test]
fn testGetTargetsCanBeString() {
    let constraint = ClassConstraint::default();
    assert_eq!(constraint.get_targets(), Targets::One(Target::Class));
    assert_eq!(Target::Class.as_str(), "class");
}

#[test]
fn testGetTargetsCanBeArray() {
    let constraint = ConstraintA::new(Value::Null, Value::Null, None);
    assert_eq!(
        constraint.get_targets(),
        Targets::List(vec![Target::Property, Target::Class])
    );
}

#[test]
fn testGetErrorNameForUnknownCode() {
    // Constraint::getErrorName(1): `Constraint` has no error names.
    let error = get_error_name("Symfony\\Component\\Validator\\Constraint", &[], "1").unwrap_err();
    assert_eq!(error.class, Class::InvalidArgument);
}

#[test]
fn testSerialize() -> TestResult {
    let constraint = foo_bar(None);
    let restored = round_trip(&constraint, "ConstraintA(foo, bar)")?;
    assert_eq!(as_a(&constraint), restored);
    Ok(())
}

#[test]
fn testSerializeInitializesGroupsOptionToDefault() -> TestResult {
    let constraint = round_trip(&foo_bar(None), "ConstraintA(foo, bar)")?;
    let expected = foo_bar(Some(&["Default"]));
    assert_eq!(as_a(&expected), constraint);
    // the same bytes as `new ConstraintA('foo', 'bar', ['Default'])`
    assert_eq!(
        recorded("ConstraintA(foo, bar)"),
        recorded("ConstraintA(foo, bar, [Default])")
    );
    Ok(())
}

#[test]
fn testSerializeKeepsCustomGroups() -> TestResult {
    let constraint = round_trip(
        &foo_bar(Some(&["MyGroup"])),
        "ConstraintA(foo, bar, [MyGroup])",
    )?;
    assert_eq!(constraint.base.groups(), ["MyGroup"]);
    Ok(())
}

/// `CustomRegex extends Regex`: its constructor calls
/// `parent::__construct(pattern: '/^xxxxx$/')`.
fn custom_regex() -> Result<Regex, php2rs_rustfony_validator::Error> {
    Regex::new(RegexOptions {
        pattern: Some("/^xxxxx$/".to_owned()),
        ..RegexOptions::default()
    })
}

#[test]
fn testChildConstraintCanSatisfyRequiredOptionsOfParent() -> TestResult {
    let constraint = custom_regex()?;
    assert_eq!(constraint.pattern, "/^xxxxx$/");
    Ok(())
}

/// Over `provideErrorCodes()`.
#[rstest]
#[case(&NoSuspiciousCharacters::new(NoSuspiciousCharactersOptions::default()), NoSuspiciousCharacters::HIDDEN_OVERLAY_ERROR, "HIDDEN_OVERLAY_ERROR")]
#[case(&Bic::new(BicOptions::default()).unwrap(), Bic::INVALID_IBAN_COUNTRY_CODE_ERROR, "INVALID_IBAN_COUNTRY_CODE_ERROR")]
#[case(&Uuid::new(UuidOptions::default()), Uuid::INVALID_TIME_BASED_VERSION_ERROR, "INVALID_TIME_BASED_VERSION_ERROR")]
#[case(&Image::new(ImageOptions::default()).unwrap(), File::INVALID_EXTENSION_ERROR, "INVALID_EXTENSION_ERROR")]
#[case(&Image::new(ImageOptions::default()).unwrap(), File::FILENAME_INVALID_CHARACTERS, "FILENAME_INVALID_CHARACTERS")]
#[case(&Video::new(VideoOptions::default()).unwrap(), File::INVALID_EXTENSION_ERROR, "INVALID_EXTENSION_ERROR")]
#[case(&Video::new(VideoOptions::default()).unwrap(), File::FILENAME_INVALID_CHARACTERS, "FILENAME_INVALID_CHARACTERS")]
#[case(&Audio::new(AudioOptions::default()).unwrap(), File::INVALID_EXTENSION_ERROR, "INVALID_EXTENSION_ERROR")]
#[case(&Audio::new(AudioOptions::default()).unwrap(), File::FILENAME_INVALID_CHARACTERS, "FILENAME_INVALID_CHARACTERS")]
fn testGetErrorNameReturnsTheConstantName(
    #[case] constraint: &dyn Constraint,
    #[case] code: &str,
    #[case] constant: &str,
) {
    let name = get_error_name(constraint.class(), constraint.error_names(), code).unwrap();
    assert_eq!(name, constant);
}
