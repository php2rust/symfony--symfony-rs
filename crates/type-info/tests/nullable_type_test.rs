//! Port of NullableTypeTest.php.
//!
//! Upstream: symfony/type-info Tests/Type/NullableTypeTest.php

use php_value::Value;
use symfony_type_info::Type;
use symfony_type_info::ty::NullableType;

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
