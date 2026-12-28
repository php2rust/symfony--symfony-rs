//! Port of NullableTypeTest.php.
//!
//! Upstream: symfony/type-info Tests/Type/NullableTypeTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_type_info::ty::{CollectionType, NullableType};
use php2rs_rustfony_type_info::{IsList, Type, TypeIdentifier};

use crate::common::{TestResult, list, s};

#[test]
fn testCannotCreateWithNullableType() {
    let e = NullableType::new(Type::null()).unwrap_err();
    assert_eq!(
        e.class(),
        "Symfony\\Component\\TypeInfo\\Exception\\InvalidArgumentException"
    );
}

#[test]
fn testNullPartIsAdded() -> TestResult {
    let t = NullableType::new(Type::int())?;
    assert_eq!(t.get_types(), [Type::int(), Type::null()]);
    let t = NullableType::new(Type::union(vec![Type::int(), Type::string()])?)?;
    assert_eq!(t.get_types(), [Type::int(), Type::null(), Type::string()]);
    Ok(())
}

#[test]
fn testWrappedTypeIsSatisfiedBy() -> TestResult {
    let t = Type::Nullable(NullableType::new(Type::int())?);
    assert!(t.wrapped_type_is_satisfied_by(&|t| t.to_string() == "int"));
    let t = Type::Nullable(NullableType::new(Type::string())?);
    assert!(!t.wrapped_type_is_satisfied_by(&|t| t.to_string() == "int"));
    Ok(())
}

#[test]
fn testAccepts() -> TestResult {
    let t = Type::Nullable(NullableType::new(Type::int())?);
    assert!(!t.accepts(&s("string"))?);
    assert!(t.accepts(&Value::Int(123))?);
    assert!(t.accepts(&Value::Null)?);
    let t = Type::Nullable(NullableType::new(Type::list(Some(Type::int()))?)?);
    assert!(!t.accepts(&list(vec![s("a")]))?);
    Ok(())
}

#[test]
fn testPreservesTypesWithTheSameStringRepresentation() -> TestResult {
    let generic = Type::generic(
        Type::builtin(TypeIdentifier::Array),
        vec![Type::int(), Type::string()],
    )?;
    let collection = Type::Collection(CollectionType::new(generic.clone(), IsList::No)?);
    for types in [
        vec![generic.clone(), collection.clone()],
        vec![collection, generic],
    ] {
        let ty = NullableType::new(Type::union(types)?)?;
        assert_eq!(ty.get_types().len(), 3);
        let ty = Type::Nullable(ty);
        assert!(ty.accepts(&Value::Null)?);
        assert!(ty.accepts(&list(vec![Value::Int(123)]))?);
    }
    Ok(())
}
