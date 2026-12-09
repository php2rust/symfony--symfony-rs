//! Port of GenericTypeTest.php.
//!
//! Upstream: symfony/type-info Tests/Type/GenericTypeTest.php

use symfony_type_info::ty::GenericType;
use symfony_type_info::{Type, TypeIdentifier};

use crate::common::{TestResult, s, this};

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
