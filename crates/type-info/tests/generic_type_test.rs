//! Port of GenericTypeTest.php.
//!
//! Upstream: symfony/type-info Tests/Type/GenericTypeTest.php

use php2rs_rustfony_type_info::ty::GenericType;
use php2rs_rustfony_type_info::{Type, TypeIdentifier};

use crate::common::{TEST_CASE, TestResult, fixtures, s, this};

const SELF: &str = "Symfony\\Component\\TypeInfo\\Tests\\Type\\GenericTypeTest";

#[test]
fn testCannotCreateInvalidBuiltinType() {
    let e = GenericType::new(Type::int(), vec![Type::string()]).unwrap_err();
    assert_eq!(
        e.class(),
        "Symfony\\Component\\TypeInfo\\Exception\\InvalidArgumentException"
    );
}

#[test]
fn testToString() -> TestResult {
    let t = GenericType::new(Type::builtin(TypeIdentifier::Array), vec![Type::bool()])?;
    assert_eq!(t.to_string(), "array<bool>");

    let t = GenericType::new(
        Type::builtin(TypeIdentifier::Array),
        vec![Type::string(), Type::bool()],
    )?;
    assert_eq!(t.to_string(), "array<string, bool>");

    let t = GenericType::new(
        Type::object_of(SELF),
        vec![
            Type::union(vec![Type::bool(), Type::string()])?,
            Type::int(),
            Type::float(),
        ],
    )?;
    assert_eq!(t.to_string(), format!("{SELF}<bool|string, int, float>"));
    Ok(())
}

#[test]
fn testIsIdentifiedBy() -> TestResult {
    fixtures();
    let t = Type::Generic(GenericType::new(
        Type::builtin(TypeIdentifier::Array),
        vec![Type::bool()],
    )?);
    assert!(t.is_identified_by(&[TypeIdentifier::Array.into()]));
    assert!(t.is_identified_by(&["array".into()]));
    assert!(t.is_identified_by(&[TypeIdentifier::Int.into(), TypeIdentifier::Array.into()]));
    assert!(!t.is_identified_by(&[TypeIdentifier::Bool.into()]));
    assert!(!t.is_identified_by(&[]));

    let t = Type::Generic(GenericType::new(
        Type::object_of(SELF),
        vec![Type::string()],
    )?);
    assert!(t.is_identified_by(&[TypeIdentifier::Object.into()]));
    assert!(t.is_identified_by(&[SELF.into()]));
    assert!(t.is_identified_by(&[TEST_CASE.into()]));
    assert!(!t.is_identified_by(&[TypeIdentifier::String.into()]));
    assert!(!t.is_identified_by(&["stdClass".into()]));
    Ok(())
}

#[test]
fn testWrappedTypeIsSatisfiedBy() -> TestResult {
    let t = Type::Generic(GenericType::new(
        Type::builtin(TypeIdentifier::Array),
        vec![Type::bool()],
    )?);
    assert!(t.wrapped_type_is_satisfied_by(&|t| t.to_string() == "array"));

    let t = Type::Generic(GenericType::new(
        Type::builtin(TypeIdentifier::Iterable),
        vec![Type::bool()],
    )?);
    assert!(!t.wrapped_type_is_satisfied_by(&|t| t.to_string() == "array"));
    Ok(())
}

#[test]
fn testAccepts() -> TestResult {
    let t = Type::Generic(GenericType::new(
        Type::object_of(SELF),
        vec![Type::string()],
    )?);
    assert!(!t.accepts(&s("string"))?);
    assert!(t.accepts(&this(SELF))?);
    Ok(())
}
