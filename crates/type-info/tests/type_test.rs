//! Port of TypeTest.php.
//!
//! Upstream: symfony/type-info Tests/TypeTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_type_info::reflection::Subject;
use php2rs_rustfony_type_info::ty::{ArrayShapeType, ObjectShapeType};
use php2rs_rustfony_type_info::type_resolver::{TypeResolver, TypeResolverInterface};
use php2rs_rustfony_type_info::{Exception, IsList, Traversal, Type, TypeIdentifier, TypeMismatch};
use rstest::rstest;

use crate::common::{Entries, TestResult, arr, i, item, k, list, s, std_object};

#[test]
fn testIsIdentifiedBy() -> TestResult {
    let object = [TypeIdentifier::Object.into()];
    assert!(
        Type::intersection(vec![
            Type::object_of("Iterator"),
            Type::object_of("Stringable")
        ])?
        .is_identified_by(&object)
    );
    assert!(
        Type::union(vec![Type::int(), Type::string()])?
            .is_identified_by(&[TypeIdentifier::Int.into()])
    );
    assert!(
        Type::collection(Type::object_of("Iterator"), None, None, IsList::No)?
            .is_identified_by(&object)
    );
    assert!(
        Type::generic(Type::object_of("Iterator"), vec![Type::string()])?.is_identified_by(&object)
    );
    assert!(
        Type::nullable(Type::union(vec![
            Type::collection(Type::object_of("Iterator"), None, None, IsList::No)?,
            Type::string(),
        ])?)?
        .is_identified_by(&object)
    );
    Ok(())
}

#[test]
fn testIsNullable() -> TestResult {
    assert!(Type::null().is_nullable());
    assert!(Type::mixed().is_nullable());
    assert!(Type::nullable(Type::int())?.is_nullable());
    assert!(!Type::int().is_nullable());
    Ok(())
}

#[test]
fn testIsSatisfiedBy() -> TestResult {
    let int_or_string = Type::union(vec![Type::int(), Type::string()])?;
    assert!(int_or_string.is_satisfied_by(&|t| t.to_string() == "int"));
    assert!(int_or_string.is_satisfied_by(&|t| t.as_union().is_some()));
    let list = Type::list(Some(Type::int()))?;
    assert!(list.is_satisfied_by(&|t| {
        t.as_collection()
            .is_some_and(|c| c.get_collection_value_type().to_string() == "int")
    }));
    assert!(!list.is_satisfied_by(&|t| t.to_string() == "int"));
    Ok(())
}

#[test]
fn testTraverse() -> TestResult {
    assert_eq!(Type::int().traverse(Traversal::All), [Type::int()]);

    let int_or_string = Type::union(vec![Type::int(), Type::string()])?;
    assert_eq!(
        int_or_string.traverse(Traversal::All),
        [int_or_string.clone(), Type::int(), Type::string()]
    );
    assert_eq!(
        int_or_string.traverse(Traversal::Wrapped),
        std::slice::from_ref(&int_or_string)
    );

    let generic = Type::generic(Type::object_of("Traversable"), vec![Type::string()])?;
    assert_eq!(
        generic.traverse(Traversal::All),
        [generic.clone(), Type::object_of("Traversable")]
    );
    assert_eq!(
        generic.traverse(Traversal::Composite),
        std::slice::from_ref(&generic)
    );

    let nullable = Type::nullable(Type::int())?;
    assert_eq!(
        nullable.traverse(Traversal::All),
        [nullable.clone(), Type::int(), Type::null()]
    );
    assert_eq!(
        nullable.traverse(Traversal::Wrapped),
        [nullable.clone(), Type::int()]
    );
    assert_eq!(
        nullable.traverse(Traversal::Composite),
        [nullable.clone(), Type::int(), Type::null()]
    );
    assert_eq!(
        nullable.traverse(Traversal::None),
        std::slice::from_ref(&nullable)
    );
    Ok(())
}

/// `Type::template('T')`.
fn template() -> Type {
    Type::template("T", None)
}

/// `replaceTemplate($replacement)`.
fn replace_template(replacement: Type) -> impl FnMut(Type) -> Type {
    move |t| match &t {
        Type::Template(template) if template.get_name() == "T" => replacement.clone(),
        _ => t,
    }
}

type MapRows = Result<Vec<(Type, Type)>, Exception>;

fn mapped_composed_types() -> MapRows {
    let iterator = || Type::object_of("Iterator");
    let t = template;
    let intersection = Type::intersection(vec![iterator(), Type::object_of("Stringable")])?;
    Ok(vec![
        (Type::int(), Type::int()),
        (t(), Type::int()),
        (
            Type::template("U", Some(t())),
            Type::template("U", Some(Type::int())),
        ),
        (
            Type::union(vec![t(), Type::string()])?,
            Type::union(vec![Type::int(), Type::string()])?,
        ),
        (Type::nullable(t())?, Type::nullable(Type::int())?),
        (intersection.clone(), intersection),
        (
            Type::generic(iterator(), vec![t()])?,
            Type::generic(iterator(), vec![Type::int()])?,
        ),
        (Type::list(Some(t()))?, Type::list(Some(Type::int()))?),
    ])
}

fn mapped_shapes() -> MapRows {
    let t = template;
    let array_shape = |ty: Type, extra_key: Type| {
        Type::array_shape(
            vec![
                (k("a"), Type::list(Some(ty.clone()))?.into()),
                (k("b"), item(Type::string(), true)),
            ],
            false,
            Some(extra_key),
            Some(ty),
        )
    };
    let object_shape = |ty: Type| {
        Type::object_shape(vec![
            (k("a"), ty.into()),
            (k("b"), item(Type::string(), true)),
        ])
    };
    let list_shape = |ty: Type| {
        ArrayShapeType::with_list(
            vec![(i(0), item(ty.clone(), false))],
            Some(Type::int()),
            Some(ty),
            IsList::Yes,
        )
        .map(Type::ArrayShape)
    };
    let int_shape = || vec![(k("a"), item(Type::int(), false))];
    let same_array = Type::ArrayShape(ArrayShapeType::new(int_shape(), None, None)?);
    let same_object = Type::ObjectShape(ObjectShapeType::new(int_shape()));
    Ok(vec![
        (
            array_shape(t(), Type::template("T", Some(Type::string())))?,
            array_shape(Type::int(), Type::int())?,
        ),
        (object_shape(t()), object_shape(Type::int())),
        (list_shape(t())?, list_shape(Type::int())?),
        (same_array.clone(), same_array),
        (same_object.clone(), same_object),
    ])
}

#[rstest]
#[case::composed_types(mapped_composed_types)]
#[case::shapes(mapped_shapes)]
fn testMap(#[case] rows: fn() -> MapRows) -> TestResult {
    for (ty, expected) in rows()? {
        assert_eq!(ty, ty.map(&mut |t| t)?);
        assert_eq!(expected, ty.map(&mut replace_template(Type::int()))?);
    }
    Ok(())
}

#[test]
fn testMapVisitsTypesBottomUp() -> TestResult {
    let mut visited = Vec::new();
    Type::nullable(Type::list(Some(Type::string()))?)?.map(&mut |t| {
        visited.push(t.to_string());
        t
    })?;

    assert_eq!(
        visited,
        [
            "array",
            "int",
            "string",
            "array<int, string>",
            "list<string>",
            "list<string>|null"
        ]
    );
    Ok(())
}

#[test]
fn testMapGivesRebuiltTypesToMapper() -> TestResult {
    let t = || Type::template("T", Some(Type::object_of("Stringable")));
    let iterator = || Type::object_of("Iterator");
    for (ty, rebuilt_type) in [
        (Type::union(vec![t(), Type::string()])?, "Countable|string"),
        (Type::nullable(t())?, "Countable|null"),
        (
            Type::intersection(vec![iterator(), t()])?,
            "Countable&Iterator",
        ),
        (Type::generic(iterator(), vec![t()])?, "Iterator<Countable>"),
        (Type::list(Some(t()))?, "list<Countable>"),
        (
            Type::array_shape(vec![(k("a"), t().into())], true, None, None)?,
            "array{'a': Countable}",
        ),
        (
            Type::object_shape(vec![(k("a"), t().into())]),
            "object{'a': Countable}",
        ),
    ] {
        let mut replace = replace_template(Type::object_of("Countable"));
        let mapped = Type::list(Some(ty))?.map(&mut |t| {
            if t.to_string() == rebuilt_type {
                Type::bool()
            } else {
                replace(t)
            }
        })?;
        assert_eq!(Type::list(Some(Type::bool()))?, mapped, "{rebuilt_type}");
    }
    Ok(())
}

#[test]
fn testMapReducesComposedTypes() -> TestResult {
    let iterator = || Type::object_of("Iterator");
    let with = |ty: Type| Type::union(vec![template(), ty]);
    for (expected, ty, replacement) in [
        (Type::int(), with(Type::int())?, Type::int()),
        (
            Type::nullable(Type::int())?,
            with(Type::int())?,
            Type::nullable(Type::int())?,
        ),
        (Type::mixed(), with(Type::int())?, Type::mixed()),
        (Type::int(), with(Type::int())?, Type::never()),
        (Type::null(), Type::nullable(template())?, Type::never()),
        (Type::bool(), with(Type::false_type())?, Type::true_type()),
        (
            Type::union(vec![Type::bool(), Type::int()])?,
            Type::union(vec![template(), Type::bool(), Type::int()])?,
            Type::false_type(),
        ),
        (Type::object(), with(iterator())?, Type::object()),
        (
            Type::nullable(Type::object())?,
            with(Type::object())?,
            Type::nullable(iterator())?,
        ),
    ] {
        assert_eq!(
            expected,
            ty.map(&mut replace_template(replacement))?,
            "{ty}"
        );
    }

    let intersection = Type::intersection(vec![iterator(), Type::object_of("Stringable")])?;
    let mapped = intersection.map(&mut |t| {
        if t.to_string() == "Stringable" {
            iterator()
        } else {
            t
        }
    })?;
    assert_eq!(iterator(), mapped);
    Ok(())
}

#[test]
fn testMapPreservesTypesWithTheSameStringRepresentation() -> TestResult {
    let generic = Type::generic(
        Type::object_of("ArrayIterator"),
        vec![Type::int(), Type::string()],
    )?;
    let collection = Type::collection(generic.clone(), None, None, IsList::No)?;
    let t = Type::template("T", Some(Type::object_of("ArrayIterator")));

    let union = Type::union(vec![t.clone(), collection.clone()])?
        .map(&mut replace_template(generic.clone()))?;
    assert!(matches!(&union, Type::Union(union) if union.get_types().len() == 2));

    let intersection =
        Type::intersection(vec![t, collection])?.map(&mut replace_template(generic))?;
    assert!(matches!(&intersection, Type::Intersection(parts) if parts.get_types().len() == 2));
    Ok(())
}

#[test]
fn testMapThrowsOnInvalidComposedType() -> TestResult {
    let error = Type::union(vec![template(), Type::int()])?
        .map(&mut replace_template(Type::void()))
        .unwrap_err();
    assert_eq!(
        error.class(),
        "Symfony\\Component\\TypeInfo\\Exception\\InvalidArgumentException"
    );
    Ok(())
}

/// A case, the type, the value and its mismatches.
type MismatchRow = (&'static str, Type, Value, Vec<TypeMismatch>);
type MismatchRows = Result<Vec<MismatchRow>, Exception>;

fn mismatch(path: &str, expected: Type, actual: &str) -> TypeMismatch {
    TypeMismatch::new(path, expected, Some(actual))
}

fn missing(path: &str, expected: Type) -> TypeMismatch {
    TypeMismatch::new(path, expected, None::<String>)
}

/// `[$type]`: a row whose value itself mismatches.
fn whole(name: &'static str, ty: Type, value: Value, actual: &str) -> MismatchRow {
    let mismatches = vec![mismatch("", ty.clone(), actual)];
    (name, ty, value, mismatches)
}

const fn n(value: i64) -> Value {
    Value::Int(value)
}

fn mismatches_of_types() -> MismatchRows {
    let list_of = |ty: Type| Type::list(Some(ty));
    let iterator = Entries::object("ArrayIterator", "IteratorAggregate", vec![(n(0), s("1"))]);
    Ok(vec![
        ("accepted", Type::int(), n(1), Vec::new()),
        whole("builtin", Type::int(), s("1"), "string"),
        whole(
            "object",
            Type::object_of("Countable"),
            std_object(&[]),
            "stdClass",
        ),
        whole("nullable", Type::nullable(Type::int())?, s("1"), "string"),
        whole(
            "union",
            Type::union(vec![Type::int(), Type::string()])?,
            Value::Float(1.5),
            "float",
        ),
        (
            "list items",
            list_of(Type::int())?,
            list(vec![n(1), s("2"), n(3), s("4")]),
            vec![
                mismatch("[1]", Type::int(), "string"),
                mismatch("[3]", Type::int(), "string"),
            ],
        ),
        whole(
            "not a list",
            list_of(Type::int())?,
            arr(&[(i(1), n(1))]),
            "array",
        ),
        whole(
            "collection key",
            Type::dict(Some(Type::int()))?,
            list(vec![n(1)]),
            "array",
        ),
        (
            "nested collections",
            list_of(list_of(Type::int())?)?,
            list(vec![list(vec![n(1)]), list(vec![n(2), s("3")])]),
            vec![mismatch("[1][1]", Type::int(), "string")],
        ),
        whole(
            "not an array",
            Type::iterable(Some(Type::int()), None)?,
            iterator,
            "ArrayIterator",
        ),
    ])
}

/// `['foo' => Type::bool(), 'bar' => ['type' => Type::string(), 'optional' => true]]`.
fn foo_bar_shape() -> Result<Type, Exception> {
    Type::array_shape(
        vec![
            (k("foo"), Type::bool().into()),
            (k("bar"), item(Type::string(), true)),
        ],
        true,
        None,
        None,
    )
}

fn mismatches_of_array_shapes() -> MismatchRows {
    let shape = foo_bar_shape()?;
    let true_foo = || (k("foo"), Value::Bool(true));
    let unsealed = Type::array_shape(
        vec![(k("foo"), Type::bool().into())],
        false,
        Some(Type::string()),
        Some(Type::int()),
    )?;
    let list_shape = Type::ArrayShape(ArrayShapeType::with_list(
        vec![(i(0), item(Type::int(), false))],
        Some(Type::int()),
        Some(Type::string()),
        IsList::Yes,
    )?);
    Ok(vec![
        whole("array shape", shape.clone(), s("foo"), "string"),
        (
            "array shape missing key",
            shape.clone(),
            arr(&[]),
            vec![missing("[foo]", Type::bool())],
        ),
        (
            "array shape value",
            shape.clone(),
            arr(&[true_foo(), (k("bar"), n(1))]),
            vec![mismatch("[bar]", Type::string(), "int")],
        ),
        (
            "array shape extra key",
            shape.clone(),
            arr(&[true_foo(), (k("baz"), n(1))]),
            vec![mismatch("[baz]", Type::never(), "int")],
        ),
        (
            "array shape in a list",
            Type::list(Some(shape))?,
            list(vec![arr(&[true_foo()]), arr(&[(k("foo"), s("x"))])]),
            vec![mismatch("[1][foo]", Type::bool(), "string")],
        ),
        (
            "unsealed array shape extra value",
            unsealed.clone(),
            arr(&[true_foo(), (k("baz"), s("1"))]),
            vec![mismatch("[baz]", Type::int(), "string")],
        ),
        (
            "unsealed array shape extra key",
            unsealed,
            arr(&[true_foo(), (i(1), n(1))]),
            vec![mismatch("[1]", Type::never(), "int")],
        ),
        (
            "list shape extra value",
            list_shape.clone(),
            list(vec![n(1), n(2)]),
            vec![mismatch("[1]", Type::string(), "int")],
        ),
        whole(
            "list shape not a list",
            list_shape,
            arr(&[(i(0), n(1)), (k("key"), s("value"))]),
            "array",
        ),
    ])
}

fn mismatches_of_object_shapes() -> MismatchRows {
    let with_baz = Type::object_shape(vec![(k("baz"), Type::int().into())]);
    let shape = Type::object_shape(vec![
        (k("foo"), Type::bool().into()),
        (k("bar"), item(with_baz, true)),
    ]);
    let true_foo = || (k("foo"), Value::Bool(true));
    let list_in_shape = vec![(k("foo"), Type::list(Some(Type::int()))?.into())];
    Ok(vec![
        whole("object shape", shape.clone(), arr(&[]), "array"),
        (
            "object shape missing property",
            shape.clone(),
            std_object(&[]),
            vec![missing("foo", Type::bool())],
        ),
        (
            "object shape nested property",
            shape.clone(),
            std_object(&[true_foo(), (k("bar"), std_object(&[(k("baz"), s("1"))]))]),
            vec![mismatch("bar.baz", Type::int(), "string")],
        ),
        (
            "object shape extra property",
            shape.clone(),
            std_object(&[true_foo(), (k("qux"), n(1))]),
            vec![mismatch("qux", Type::never(), "int")],
        ),
        (
            "object shape in a list",
            Type::list(Some(shape))?,
            list(vec![std_object(&[(k("foo"), n(1))])]),
            vec![mismatch("[0].foo", Type::bool(), "int")],
        ),
        (
            "list in an object shape",
            Type::object_shape(list_in_shape),
            std_object(&[(k("foo"), list(vec![s("1")]))]),
            vec![mismatch("foo[0]", Type::int(), "string")],
        ),
    ])
}

fn mismatches_of_unions() -> MismatchRows {
    let shape = foo_bar_shape()?;
    let resolved = TypeResolver::create(None).resolve(&Subject::String(
        "array{data: list<array{id: string, shipment?: array{departure?: string|null, ...}|null, ...}>, ...}",
    ), None)?;
    let shipment = arr(&[(k("departure"), n(20_260_918))]);
    let row = arr(&[(k("id"), s("A-1")), (k("shipment"), shipment)]);
    Ok(vec![
        (
            "union member of the same kind",
            Type::nullable(shape.clone())?,
            arr(&[(k("foo"), n(1))]),
            vec![mismatch("[foo]", Type::bool(), "int")],
        ),
        whole(
            "union members of the same kind",
            Type::union(vec![Type::list(Some(Type::int()))?, shape])?,
            list(vec![n(1), s("2")]),
            "array",
        ),
        (
            "resolved type",
            resolved,
            arr(&[(k("data"), list(vec![row]))]),
            vec![mismatch(
                "[data][0][shipment][departure]",
                Type::nullable(Type::string())?,
                "int",
            )],
        ),
    ])
}

#[rstest]
#[case::types(mismatches_of_types)]
#[case::array_shapes(mismatches_of_array_shapes)]
#[case::object_shapes(mismatches_of_object_shapes)]
#[case::unions(mismatches_of_unions)]
fn testGetMismatches(#[case] rows: fn() -> MismatchRows) -> TestResult {
    crate::common::fixtures();
    for (name, ty, value, expected) in rows()? {
        assert_eq!(expected, ty.get_mismatches(&value)?, "{name}");
        assert_eq!(expected.is_empty(), ty.accepts(&value)?, "{name}");
    }
    Ok(())
}
