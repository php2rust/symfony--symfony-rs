//! Port of CollectionTypeTest.php.
//!
//! Upstream: symfony/type-info Tests/Type/CollectionTypeTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::iteration::Generator;
use php2rs_compatibility_tools::value::object::{ArrayIterator, ArrayObject};
use php2rs_rustfony_type_info::ty::{CollectionType, GenericType};
use php2rs_rustfony_type_info::{IsList, Type, TypeIdentifier};

use crate::common::{Entries, TestResult, arr, i, k, s, types_with_the_same_string};

#[expect(
    clippy::unwrap_used,
    reason = "a test helper; a failure fails the test"
)]
fn array_of(variables: Vec<Type>) -> Type {
    Type::generic(Type::builtin(TypeIdentifier::Array), variables).unwrap()
}

fn array_object(value: &Value) -> Value {
    let Value::Array(array) = value else {
        unreachable!("an array")
    };
    Value::new_object(ArrayObject::new(array.clone()))
}

#[test]
fn testCannotCreateInvalidBuiltinType() {
    let e = CollectionType::new(Type::int(), IsList::No).unwrap_err();
    assert_eq!(
        e.class(),
        "Symfony\\Component\\TypeInfo\\Exception\\InvalidArgumentException"
    );
}

#[test]
fn testCanOnlyConstructListWithIntKeyType() {
    CollectionType::new(array_of(vec![Type::int(), Type::bool()]), IsList::Yes).unwrap();
    let e =
        CollectionType::new(array_of(vec![Type::string(), Type::bool()]), IsList::Yes).unwrap_err();
    assert_eq!(
        e.class(),
        "Symfony\\Component\\TypeInfo\\Exception\\InvalidArgumentException"
    );
}

#[test]
fn testIsList() -> TestResult {
    let t = CollectionType::new(array_of(vec![Type::bool()]), IsList::No)?;
    assert!(!t.is_list());
    let t = CollectionType::new(array_of(vec![Type::bool()]), IsList::Yes)?;
    assert!(t.is_list());
    Ok(())
}

#[test]
fn testGetCollectionKeyType() -> TestResult {
    let t = CollectionType::new(Type::builtin(TypeIdentifier::Array), IsList::No)?;
    assert_eq!(t.get_collection_key_type(), Type::array_key());
    let t = CollectionType::new(array_of(vec![Type::bool()]), IsList::No)?;
    assert_eq!(t.get_collection_key_type(), Type::int());
    let t = CollectionType::new(array_of(vec![Type::string(), Type::bool()]), IsList::No)?;
    assert_eq!(t.get_collection_key_type(), Type::string());
    let t = CollectionType::new(
        Type::Generic(GenericType::new(
            Type::builtin(TypeIdentifier::Iterable),
            Vec::new(),
        )?),
        IsList::No,
    )?;
    assert_eq!(t.get_collection_key_type(), Type::array_key());
    Ok(())
}

#[test]
fn testGetCollectionValueType() -> TestResult {
    let t = CollectionType::new(Type::builtin(TypeIdentifier::Array), IsList::No)?;
    assert_eq!(t.get_collection_value_type(), Type::mixed());
    let t = CollectionType::new(array_of(vec![Type::bool()]), IsList::No)?;
    assert_eq!(t.get_collection_value_type(), Type::bool());
    let t = CollectionType::new(
        Type::Generic(GenericType::new(
            Type::builtin(TypeIdentifier::Array),
            vec![Type::string(), Type::bool()],
        )?),
        IsList::No,
    )?;
    assert_eq!(t.get_collection_value_type(), Type::bool());
    let t = CollectionType::new(
        Type::Generic(GenericType::new(
            Type::builtin(TypeIdentifier::Iterable),
            Vec::new(),
        )?),
        IsList::No,
    )?;
    assert_eq!(t.get_collection_value_type(), Type::mixed());
    Ok(())
}

#[test]
fn testWrappedTypeIsSatisfiedBy() -> TestResult {
    let t = Type::Collection(CollectionType::new(
        Type::builtin(TypeIdentifier::Array),
        IsList::No,
    )?);
    assert!(t.wrapped_type_is_satisfied_by(&|t| t.to_string() == "array"));
    let t = Type::Collection(CollectionType::new(
        Type::builtin(TypeIdentifier::Iterable),
        IsList::No,
    )?);
    assert!(!t.wrapped_type_is_satisfied_by(&|t| t.to_string() == "array"));
    Ok(())
}

#[test]
fn testToString() -> TestResult {
    let t = CollectionType::new(Type::builtin(TypeIdentifier::Iterable), IsList::No)?;
    assert_eq!(t.to_string(), "iterable");
    let t = CollectionType::new(array_of(vec![Type::bool()]), IsList::No)?;
    assert_eq!(t.to_string(), "array<bool>");
    let t = CollectionType::new(
        Type::Generic(GenericType::new(
            Type::builtin(TypeIdentifier::Array),
            vec![Type::string(), Type::bool()],
        )?),
        IsList::No,
    )?;
    assert_eq!(t.to_string(), "array<string, bool>");
    let t = CollectionType::new(array_of(vec![Type::bool()]), IsList::Yes)?;
    assert_eq!(t.to_string(), "list<bool>");
    Ok(())
}

#[test]
fn testAccepts() -> TestResult {
    let yes = Value::Bool(true);
    let no = Value::Bool(false);
    let foo_bar = arr(&[(k("foo"), yes.clone()), (k("bar"), yes.clone())]);
    let foo_bar_int = arr(&[(k("foo"), yes.clone()), (k("bar"), Value::Int(123))]);
    let one = arr(&[(i(1), yes.clone())]);
    let foo = arr(&[(k("foo"), yes.clone())]);
    let zero_one = arr(&[(i(0), yes.clone()), (i(1), no.clone())]);
    let zero_two = arr(&[(i(0), yes.clone()), (i(2), no)]);
    let zero_one_string = arr(&[(i(0), yes), (i(1), Value::from("string"))]);

    let ty = Type::Collection(CollectionType::new(
        array_of(vec![Type::string(), Type::bool()]),
        IsList::No,
    )?);
    assert!(!ty.accepts(&array_object(&foo_bar))?);
    assert!(ty.accepts(&foo_bar)?);
    assert!(!ty.accepts(&foo_bar_int)?);
    assert!(!ty.accepts(&one)?);

    let ty = Type::Collection(CollectionType::new(
        array_of(vec![Type::int(), Type::bool()]),
        IsList::No,
    )?);
    assert!(ty.accepts(&one)?);
    assert!(!ty.accepts(&foo)?);

    let ty = Type::Collection(CollectionType::new(
        array_of(vec![Type::int(), Type::bool()]),
        IsList::Yes,
    )?);
    assert!(ty.accepts(&zero_one)?);
    assert!(!ty.accepts(&zero_two)?);

    let iterable =
        |variables| Type::generic(Type::builtin(TypeIdentifier::Iterable), variables).unwrap();
    let ty = Type::Collection(CollectionType::new(
        iterable(vec![Type::string(), Type::bool()]),
        IsList::No,
    )?);
    assert!(ty.accepts(&array_object(&foo_bar))?);
    assert!(!ty.accepts(&array_object(&foo_bar_int))?);
    assert!(!ty.accepts(&array_object(&one))?);

    let ty = Type::Collection(CollectionType::new(
        iterable(vec![Type::int(), Type::bool()]),
        IsList::No,
    )?);
    assert!(ty.accepts(&array_object(&one))?);
    assert!(!ty.accepts(&array_object(&foo))?);
    assert!(ty.accepts(&array_object(&zero_one))?);
    assert!(!ty.accepts(&array_object(&zero_one_string))?);
    Ok(())
}

#[test]
fn testCannotCreateIterableList() {
    let e = CollectionType::new(
        Type::generic(Type::builtin(TypeIdentifier::Iterable), vec![Type::bool()]).unwrap(),
        IsList::Yes,
    )
    .unwrap_err();
    assert_eq!(
        e.class(),
        "Symfony\\Component\\TypeInfo\\Exception\\InvalidArgumentException"
    );
    assert_eq!(
        e.message(),
        "Cannot create a \"Symfony\\Component\\TypeInfo\\Type\\CollectionType\" as list when type is not \"array\"."
    );
}

#[test]
fn testMergeCollectionValueTypes() -> TestResult {
    let merge = CollectionType::merge_collection_value_types;
    assert_eq!(merge(&[Type::int()])?, Type::int());
    assert_eq!(
        merge(&[Type::int(), Type::string()])?,
        Type::union(vec![Type::int(), Type::string()])?
    );
    assert_eq!(merge(&[Type::int(), Type::mixed()])?, Type::mixed());
    assert_eq!(
        merge(&[Type::int(), Type::true_type()])?,
        Type::union(vec![Type::int(), Type::true_type()])?
    );
    assert_eq!(
        merge(&[Type::true_type(), Type::false_type(), Type::true_type()])?,
        Type::bool()
    );
    assert_eq!(
        merge(&[Type::object_of("Stringable"), Type::object_of("Countable")])?,
        Type::union(vec![
            Type::object_of("Stringable"),
            Type::object_of("Countable")
        ])?
    );
    assert_eq!(
        merge(&[Type::object_of("Stringable"), Type::object()])?,
        Type::object()
    );
    Ok(())
}

#[test]
fn testCannotMergeEmptyCollectionValueTypes() {
    let e = CollectionType::merge_collection_value_types(&[]).unwrap_err();
    assert_eq!(
        e.class(),
        "Symfony\\Component\\TypeInfo\\Exception\\InvalidArgumentException"
    );
    assert_eq!(e.message(), "The $types cannot be empty.");
}

/// The rows `testAccepts()` got with 8.1.14.
#[test]
fn accepts_checks_the_entries_of_iterator_aggregates_and_array_iterators() -> TestResult {
    let t = Type::iterable(Some(Type::bool()), Some(Type::int()))?;
    let iterator = |value: Value| {
        let Value::Array(array) = arr(&[(i(1), value)]) else {
            unreachable!("an array")
        };
        Value::new_object(ArrayIterator::new(array))
    };
    assert!(t.accepts(&iterator(Value::Bool(true)))?);
    assert!(!t.accepts(&iterator(s("string")))?);

    let aggregate = Entries::object(
        "IteratorAggregate@anonymous",
        "IteratorAggregate",
        vec![(Value::Int(1), s("string"))],
    );
    assert!(!t.accepts(&aggregate)?);
    Ok(())
}

#[test]
fn testAcceptsDoesNotConsumeIterators() -> TestResult {
    let t = Type::iterable(Some(Type::bool()), Some(Type::int()))?;
    let entries = || {
        vec![
            (Value::Int(1), Value::Bool(true)),
            (Value::Int(2), s("string")),
        ]
    };

    // the invalid value is accepted on purpose: only the outer type of such
    // iterators is checked
    let generator = Generator::object(entries().into_iter().map(Ok));
    assert!(t.accepts(&generator)?);
    let Value::Object(object) = &generator else {
        unreachable!("an object")
    };
    let left = object.traverse().unwrap()?;
    assert_eq!(left.len(), 2);

    for class in ["NoRewindIterator", "SplMinHeap"] {
        let iterator = Entries::object(class, "Iterator", entries());
        assert!(t.accepts(&iterator)?);
        assert_eq!(Entries::of(&iterator).traversals(), 0);
    }
    Ok(())
}

fn union_parts(ty: &Type) -> &[Type] {
    ty.as_union()
        .unwrap_or_else(|| panic!("{ty} is a union"))
        .get_types()
}

#[test]
fn testMergeCollectionValueTypesPreservesTypesWithTheSameStringRepresentation() -> TestResult {
    for (first, second) in types_with_the_same_string() {
        assert_eq!(first.to_string(), second.to_string());
        for types in [
            [first.clone(), second.clone()],
            [second.clone(), first.clone()],
        ] {
            let merged = CollectionType::merge_collection_value_types(&types)?;
            assert_eq!(union_parts(&merged), types);
            let more = [&types[..], &[first.clone(), second.clone()]].concat();
            let merged = CollectionType::merge_collection_value_types(&more)?;
            assert_eq!(union_parts(&merged), types);
        }
    }
    Ok(())
}

#[test]
fn testMergeCollectionValueTypesPreservesNestedUnionMembers() -> TestResult {
    let generic = array_of(vec![Type::int(), Type::string()]);
    let collection = Type::Collection(CollectionType::new(generic.clone(), IsList::No)?);
    let ty = CollectionType::merge_collection_value_types(&[
        generic.clone(),
        Type::union(vec![collection.clone(), Type::int()])?,
    ])?;
    assert_eq!(union_parts(&ty), [generic, collection, Type::int()]);
    assert!(ty.accepts(&arr(&[(i(0), Value::Int(123))]))?);
    Ok(())
}

#[test]
fn testMergeCollectionValueTypesRemovesEquivalentTypes() -> TestResult {
    let generic = Type::generic(
        Type::object_of("ArrayObject"),
        vec![Type::int(), Type::string()],
    )?;
    let same = || generic.clone();
    assert_eq!(
        same(),
        CollectionType::merge_collection_value_types(&[same(), same(), same()])?
    );
    let ty = CollectionType::merge_collection_value_types(&[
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
        union_parts(&ty),
        [same(), Type::bool(), Type::int(), Type::string()]
    );
    Ok(())
}
