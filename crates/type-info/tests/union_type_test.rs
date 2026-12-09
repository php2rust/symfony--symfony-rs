//! Port of UnionTypeTest.php.
//!
//! Upstream: symfony/type-info Tests/Type/UnionTypeTest.php

use php_value::Value;
use symfony_type_info::ty::{ShapeItem, UnionType};
use symfony_type_info::{Exception, Type};

use crate::common::{TestResult, arr, k, list, s};

const INVALID_ARGUMENT: &str = "Symfony\\Component\\TypeInfo\\Exception\\InvalidArgumentException";

#[expect(
    clippy::unwrap_used,
    reason = "a test helper; a failure fails the test"
)]
fn fails(result: Result<UnionType, Exception>) {
    assert_eq!(result.unwrap_err().class(), INVALID_ARGUMENT);
}

#[test]
fn testCannotCreateWithOnlyOneType() {
    fails(UnionType::new(vec![Type::int()]));
}

#[test]
fn testCannotCreateWithUnionTypePart() {
    // `new UnionType()` throws before it can be a part.
    fails(UnionType::new(vec![]));
}

#[test]
fn testCannotCreateWithNullPart() {
    fails(UnionType::new(vec![Type::int(), Type::null()]));
}

#[test]
fn testCannotCreateWithStandaloneTypePart() {
    fails(UnionType::new(vec![Type::int(), Type::mixed()]));
}

#[test]
fn testCannotCreateWithTrueAndFalseTypeParts() {
    fails(UnionType::new(vec![Type::true_type(), Type::false_type()]));
}

#[test]
fn testCannotCreateWithMultipleBooleanTypeParts() {
    fails(UnionType::new(vec![Type::true_type(), Type::bool()]));
}

#[test]
fn testCannotCreateWithBuiltinObjectAndClassTypeParts() {
    fails(UnionType::new(vec![
        Type::object(),
        Type::object_of("DateTime"),
    ]));
}

#[test]
fn testSortTypesOnCreation() -> TestResult {
    let t = UnionType::new(vec![Type::int(), Type::string(), Type::bool()])?;
    assert_eq!(t.get_types(), [Type::bool(), Type::int(), Type::string()]);
    Ok(())
}

#[test]
fn testComposedTypesAreSatisfiedBy() -> TestResult {
    let t = Type::Union(UnionType::new(vec![
        Type::object_of("Iterator"),
        Type::int(),
    ])?);
    assert!(t.composed_types_are_satisfied_by(&|t| matches!(t, Type::Builtin(_))));
    let t = Type::Union(UnionType::new(vec![Type::int(), Type::string()])?);
    assert!(!t.composed_types_are_satisfied_by(&Type::is_object_type));
    Ok(())
}

#[test]
fn testToString() -> TestResult {
    let t = UnionType::new(vec![Type::int(), Type::string(), Type::float()])?;
    assert_eq!(t.to_string(), "float|int|string");
    let t = UnionType::new(vec![
        Type::int(),
        Type::string(),
        Type::intersection(vec![
            Type::object_of("DateTime"),
            Type::object_of("Iterator"),
        ])?,
    ])?;
    assert_eq!(t.to_string(), "(DateTime&Iterator)|int|string");
    Ok(())
}

#[test]
fn testAccepts() -> TestResult {
    let t = Type::Union(UnionType::new(vec![Type::int(), Type::bool()])?);
    assert!(!t.accepts(&s("string"))?);
    assert!(t.accepts(&Value::Int(123))?);
    assert!(t.accepts(&Value::Bool(false))?);
    let t = Type::Union(UnionType::new(vec![
        Type::list(Some(Type::int()))?,
        Type::string(),
    ])?);
    assert!(!t.accepts(&list(vec![s("a")]))?);
    let t = Type::Union(UnionType::new(vec![
        Type::array_shape(
            vec![(k("a"), ShapeItem::from(Type::int()))],
            true,
            None,
            None,
        )?,
        Type::string(),
    ])?);
    assert!(!t.accepts(&arr(&[(k("a"), s("x"))]))?);
    Ok(())
}
