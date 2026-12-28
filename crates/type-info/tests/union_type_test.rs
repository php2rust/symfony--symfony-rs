//! Port of UnionTypeTest.php.
//!
//! Upstream: symfony/type-info Tests/Type/UnionTypeTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_type_info::ty::{CollectionType, ShapeItem, UnionType};
use php2rs_rustfony_type_info::{Exception, IsList, Type, TypeIdentifier};

use crate::common::{TestResult, arr, fixtures, k, list, s, types_with_the_same_string};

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

#[test]
fn testPreservesTypesWithTheSameStringRepresentation() -> TestResult {
    fixtures();
    for (first, second) in types_with_the_same_string() {
        assert_eq!(first.to_string(), second.to_string());
        for types in [
            [first.clone(), second.clone()],
            [second.clone(), first.clone()],
        ] {
            let ty = UnionType::new(types.to_vec())?;
            assert_eq!(ty.get_types(), types);
            assert_eq!(ty.to_string(), format!("{first}|{second}"));
            let more = [&types[..], &[first.clone(), second.clone()]].concat();
            assert_eq!(UnionType::new(more)?.get_types(), types);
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
    let ty = UnionType::new(vec![
        Type::bool(),
        same(),
        Type::string(),
        same(),
        Type::int(),
        same(),
        Type::bool(),
        Type::int(),
    ])?;
    assert_eq!(
        ty.get_types(),
        [same(), Type::bool(), Type::int(), Type::string()]
    );
    Ok(())
}

#[test]
fn testAcceptsEitherTypeWithTheSameStringRepresentation() -> TestResult {
    let generic = Type::generic(
        Type::builtin(TypeIdentifier::Array),
        vec![Type::int(), Type::string()],
    )?;
    let collection = Type::Collection(CollectionType::new(generic.clone(), IsList::No)?);
    let integers = list(vec![Value::Int(123)]);
    assert!(generic.accepts(&integers)?);
    assert!(!collection.accepts(&integers)?);
    for types in [
        vec![generic.clone(), collection.clone()],
        vec![collection, generic],
    ] {
        assert!(Type::union(types)?.accepts(&integers)?);
    }
    Ok(())
}
