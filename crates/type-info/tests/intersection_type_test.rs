//! Port of IntersectionTypeTest.php.
//!
//! Upstream: symfony/type-info Tests/Type/IntersectionTypeTest.php

use php2rs_compatibility_tools::value::object::{ArrayIterator, ArrayObject};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_type_info::ty::{CollectionType, IntersectionType, UnionType};
use php2rs_rustfony_type_info::{Exception, IsList, Type};

use crate::common::{
    COUNTABLE_CLASS, TestResult, fixtures, instance, object_types_with_the_same_string, s,
};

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

#[test]
fn testPreservesTypesWithTheSameStringRepresentation() -> TestResult {
    fixtures();
    let templates = [("Countable", "Traversable")].map(|(a, b)| {
        let template = |bound| Type::template("T", Some(Type::object_of(bound)));
        (template(a), template(b))
    });
    for (first, second) in object_types_with_the_same_string()
        .into_iter()
        .chain(templates)
    {
        assert_eq!(first.to_string(), second.to_string());
        for types in [
            [first.clone(), second.clone()],
            [second.clone(), first.clone()],
        ] {
            let ty = IntersectionType::new(types.to_vec())?;
            assert_eq!(ty.get_types(), types);
            assert_eq!(ty.to_string(), format!("{first}&{second}"));
            let more = [&types[..], &[first.clone(), second.clone()]].concat();
            assert_eq!(IntersectionType::new(more)?.get_types(), types);
        }
    }
    Ok(())
}

#[test]
fn testRemovesEquivalentTypes() -> TestResult {
    let generic = Type::generic(
        Type::object_of("ArrayObject"),
        vec![Type::int(), Type::string()],
    )?;
    let same = || generic.clone();
    let ty = IntersectionType::new(vec![
        Type::object_of("Stringable"),
        same(),
        Type::object_of("Countable"),
        same(),
        same(),
        Type::object_of("Countable"),
    ])?;
    assert_eq!(
        ty.get_types(),
        [
            same(),
            Type::object_of("Countable"),
            Type::object_of("Stringable")
        ]
    );
    Ok(())
}

#[test]
fn testAcceptsEveryTypeWithTheSameStringRepresentation() -> TestResult {
    let generic = Type::generic(
        Type::object_of("ArrayObject"),
        vec![Type::int(), Type::string()],
    )?;
    let collection = Type::Collection(CollectionType::new(generic.clone(), IsList::No)?);
    let array_object = |value| Value::new_object(ArrayObject::new(PhpArray::list(vec![value])));
    let integers = array_object(Value::Int(123));
    let strings = array_object(s("value"));
    assert!(generic.accepts(&integers)?);
    assert!(!collection.accepts(&integers)?);
    for types in [
        vec![generic.clone(), collection.clone()],
        vec![collection, generic],
    ] {
        let ty = Type::intersection(types)?;
        assert!(!ty.accepts(&integers)?);
        assert!(ty.accepts(&strings)?);
    }
    Ok(())
}
