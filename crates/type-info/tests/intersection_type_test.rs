//! Port of IntersectionTypeTest.php.
//!
//! Upstream: symfony/type-info Tests/Type/IntersectionTypeTest.php

use php_value::object::{ArrayIterator, ArrayObject};
use php_value::{PhpArray, Value};
use symfony_type_info::ty::{IntersectionType, UnionType};
use symfony_type_info::{Exception, IsList, Type};

use crate::common::{COUNTABLE_CLASS, TestResult, instance, s};

const INVALID_ARGUMENT: &str = "Symfony\\Component\\TypeInfo\\Exception\\InvalidArgumentException";

#[expect(
    clippy::unwrap_used,
    reason = "a test helper; a failure fails the test"
)]
fn fails(result: Result<IntersectionType, Exception>) {
    assert_eq!(result.unwrap_err().class(), INVALID_ARGUMENT);
}

#[test]
fn testCannotCreateWithOnlyOneType() {
    fails(IntersectionType::new(vec![Type::object_of("DateTime")]));
}

#[test]
fn testCannotCreateWithUnionTypePart() -> TestResult {
    fails(IntersectionType::new(vec![
        Type::object_of("DateTime"),
        Type::Union(UnionType::new(vec![Type::int(), Type::string()])?),
    ]));
    Ok(())
}

#[test]
fn testCannotCreateWithIntersectionTypePart() -> TestResult {
    fails(IntersectionType::new(vec![
        Type::object_of("DateTime"),
        Type::Intersection(IntersectionType::new(vec![
            Type::object_of("DateTime"),
            Type::object_of("Iterator"),
        ])?),
    ]));
    Ok(())
}

#[test]
fn testCannotCreateWithNonObjectTypePart() {
    fails(IntersectionType::new(vec![
        Type::object_of("DateTime"),
        Type::int(),
    ]));
}

#[test]
fn testCannotCreateWithNullableTypePart() -> TestResult {
    fails(IntersectionType::new(vec![
        Type::object_of("DateTime"),
        Type::nullable(Type::object_of("Stringable"))?,
    ]));
    Ok(())
}

#[test]
fn testCanCreateWithWrappingTypes() -> TestResult {
    IntersectionType::new(vec![
        Type::collection(Type::object_of("Iterator"), None, None, IsList::No)?,
        Type::generic(Type::object_of("Iterator"), vec![])?,
    ])?;
    Ok(())
}

#[test]
fn testSortTypesOnCreation() -> TestResult {
    let t = IntersectionType::new(vec![
        Type::object_of("DateTime"),
        Type::object_of("Iterator"),
        Type::object_of("Stringable"),
    ])?;
    assert_eq!(
        t.get_types(),
        [
            Type::object_of("DateTime"),
            Type::object_of("Iterator"),
            Type::object_of("Stringable")
        ]
    );
    Ok(())
}

#[test]
fn testComposedTypesAreSatisfiedBy() -> TestResult {
    let t = Type::Intersection(IntersectionType::new(vec![
        Type::object_of("Iterator"),
        Type::object_of("Stringable"),
    ])?);
    assert!(t.composed_types_are_satisfied_by(&Type::is_object_type));
    assert!(!t.composed_types_are_satisfied_by(&|t| t.get_class_name() == Some("Iterator")));
    Ok(())
}

#[test]
fn testToString() -> TestResult {
    let t = IntersectionType::new(vec![
        Type::object_of("DateTime"),
        Type::object_of("Iterator"),
        Type::object_of("Stringable"),
    ])?;
    assert_eq!(t.to_string(), "DateTime&Iterator&Stringable");
    Ok(())
}

#[test]
fn testAccepts() -> TestResult {
    let t = Type::Intersection(IntersectionType::new(vec![
        Type::object_of("Traversable"),
        Type::object_of("Countable"),
    ])?);
    let traversable_and_countable = Value::new_object(ArrayObject::new(PhpArray::new()));
    let countable = instance(COUNTABLE_CLASS);
    assert!(!t.accepts(&s("string"))?);
    assert!(!t.accepts(&countable)?);
    assert!(t.accepts(&traversable_and_countable)?);

    let t = Type::Intersection(IntersectionType::new(vec![
        Type::collection(
            Type::object_of("ArrayIterator"),
            Some(Type::int()),
            None,
            IsList::No,
        )?,
        Type::object_of("Countable"),
    ])?);
    let iterator = Value::new_object(ArrayIterator::new(PhpArray::list([s("a")])));
    assert!(!t.accepts(&iterator)?);
    Ok(())
}
