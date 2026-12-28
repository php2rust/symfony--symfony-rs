//! Port of TypeFactoryTest.php.
//!
//! Upstream: symfony/type-info Tests/TypeFactoryTest.php

use php2rs_compatibility_tools::value::iteration::Generator;
use php2rs_compatibility_tools::value::object::{ArrayIterator, Closure, GenericObject, StdClass};
use php2rs_compatibility_tools::value::{PhpArray, Value, stream};
use php2rs_rustfony_type_info::ty::{
    ArrayShapeType, BackedEnumType, BuiltinType, CollectionType, EnumType, GenericType,
    IntersectionType, NullableType, ObjectShapeType, ObjectType, TemplateType, UnionType,
};
use php2rs_rustfony_type_info::{Exception, IsList, Type, TypeIdentifier};

use crate::common::{
    ARRAY_ACCESS_CLASS, DUMMY_BACKED_ENUM, DUMMY_ENUM, Entries, TestResult, arr,
    dummy_backed_enum_one, dummy_enum_one, fixtures, i, instance, item, k, list, s,
};

const SELF: &str = "Symfony\\Component\\TypeInfo\\Tests\\TypeFactoryTest";

fn builtin(identifier: TypeIdentifier) -> Type {
    Type::Builtin(BuiltinType::new(identifier))
}

#[expect(
    clippy::unwrap_used,
    reason = "a test helper; a failure fails the test"
)]
fn collection(ty: Type, is_list: IsList) -> Type {
    Type::Collection(CollectionType::new(ty, is_list).unwrap())
}

#[expect(
    clippy::unwrap_used,
    reason = "a test helper; a failure fails the test"
)]
fn generic(ty: Type, variables: Vec<Type>) -> Type {
    Type::Generic(GenericType::new(ty, variables).unwrap())
}

#[expect(
    clippy::unwrap_used,
    reason = "a test helper; a failure fails the test"
)]
fn union(types: Vec<Type>) -> Type {
    Type::Union(UnionType::new(types).unwrap())
}

#[test]
fn testCreateBuiltin() -> TestResult {
    assert_eq!(
        builtin(TypeIdentifier::Int),
        Type::builtin(TypeIdentifier::Int)
    );
    assert_eq!(builtin(TypeIdentifier::Int), Type::builtin_named("int")?);
    assert_eq!(builtin(TypeIdentifier::Int), Type::int());
    assert_eq!(builtin(TypeIdentifier::Float), Type::float());
    assert_eq!(builtin(TypeIdentifier::String), Type::string());
    assert_eq!(builtin(TypeIdentifier::Bool), Type::bool());
    assert_eq!(builtin(TypeIdentifier::Resource), Type::resource());
    assert_eq!(builtin(TypeIdentifier::False), Type::false_type());
    assert_eq!(builtin(TypeIdentifier::True), Type::true_type());
    assert_eq!(builtin(TypeIdentifier::Callable), Type::callable());
    assert_eq!(builtin(TypeIdentifier::Null), Type::null());
    assert_eq!(builtin(TypeIdentifier::Mixed), Type::mixed());
    assert_eq!(builtin(TypeIdentifier::Void), Type::void());
    assert_eq!(builtin(TypeIdentifier::Never), Type::never());
    Ok(())
}

#[test]
fn testCreateArray() -> TestResult {
    let array = || builtin(TypeIdentifier::Array);
    let int = || builtin(TypeIdentifier::Int);
    let string = || builtin(TypeIdentifier::String);
    let bool = || builtin(TypeIdentifier::Bool);
    let mixed = || builtin(TypeIdentifier::Mixed);
    assert_eq!(
        collection(array(), IsList::No),
        Type::array(None, None, IsList::No)?
    );
    assert_eq!(
        collection(
            generic(array(), vec![union(vec![int(), string()]), bool()]),
            IsList::No
        ),
        Type::array(Some(Type::bool()), None, IsList::No)?
    );
    assert_eq!(
        collection(generic(array(), vec![string(), bool()]), IsList::No),
        Type::array(Some(Type::bool()), Some(Type::string()), IsList::No)?
    );
    assert_eq!(
        collection(generic(array(), vec![int(), bool()]), IsList::Yes),
        Type::array(Some(Type::bool()), Some(Type::int()), IsList::Yes)?
    );
    assert_eq!(
        collection(generic(array(), vec![int(), mixed()]), IsList::Yes),
        Type::list(None)?
    );
    assert_eq!(
        collection(generic(array(), vec![int(), bool()]), IsList::Yes),
        Type::list(Some(Type::bool()))?
    );
    assert_eq!(
        collection(generic(array(), vec![string(), mixed()]), IsList::No),
        Type::dict(None)?
    );
    assert_eq!(
        collection(generic(array(), vec![string(), bool()]), IsList::No),
        Type::dict(Some(Type::bool()))?
    );
    Ok(())
}

#[test]
fn testCreateIterable() -> TestResult {
    let iterable = || builtin(TypeIdentifier::Iterable);
    assert_eq!(
        collection(iterable(), IsList::No),
        Type::iterable(None, None)?
    );
    assert_eq!(
        collection(
            generic(
                iterable(),
                vec![
                    union(vec![
                        builtin(TypeIdentifier::Int),
                        builtin(TypeIdentifier::String)
                    ]),
                    builtin(TypeIdentifier::Bool),
                ]
            ),
            IsList::No
        ),
        Type::iterable(Some(Type::bool()), None)?
    );
    assert_eq!(
        collection(
            generic(
                iterable(),
                vec![
                    builtin(TypeIdentifier::String),
                    builtin(TypeIdentifier::Bool)
                ]
            ),
            IsList::No
        ),
        Type::iterable(Some(Type::bool()), Some(Type::string()))?
    );
    Ok(())
}

#[test]
fn testCreateObject() {
    assert_eq!(builtin(TypeIdentifier::Object), Type::object());
    assert_eq!(Type::Object(ObjectType::new(SELF)), Type::object_of(SELF));
}

#[test]
fn testCreateEnum() -> TestResult {
    fixtures();
    assert_eq!(
        Type::Enum(EnumType::new(DUMMY_ENUM)),
        Type::enum_of(DUMMY_ENUM, None)?
    );
    assert_eq!(
        Type::BackedEnum(BackedEnumType::new(
            DUMMY_BACKED_ENUM,
            BuiltinType::new(TypeIdentifier::String)
        )?),
        Type::enum_of(DUMMY_BACKED_ENUM, None)?
    );
    assert_eq!(
        Type::BackedEnum(BackedEnumType::new(
            DUMMY_BACKED_ENUM,
            BuiltinType::new(TypeIdentifier::Int)
        )?),
        Type::enum_of(
            DUMMY_BACKED_ENUM,
            Some(BuiltinType::new(TypeIdentifier::Int))
        )?
    );
    Ok(())
}

#[test]
fn testCreateGeneric() -> TestResult {
    assert_eq!(
        generic(
            Type::Object(ObjectType::new(SELF)),
            vec![builtin(TypeIdentifier::Int)]
        ),
        Type::generic(Type::object_of(SELF), vec![Type::int()])?
    );
    Ok(())
}

#[test]
fn testCreateTemplate() {
    assert_eq!(
        Type::Template(TemplateType::new("T", builtin(TypeIdentifier::Int))),
        Type::template("T", Some(Type::int()))
    );
    assert_eq!(
        Type::Template(TemplateType::new("T", Type::mixed())),
        Type::template("T", None)
    );
}

#[test]
fn testCreateUnion() -> TestResult {
    assert_eq!(
        union(vec![
            builtin(TypeIdentifier::Int),
            Type::Object(ObjectType::new(SELF))
        ]),
        Type::union(vec![Type::int(), Type::object_of(SELF)])?
    );
    assert_eq!(
        union(vec![
            builtin(TypeIdentifier::Int),
            builtin(TypeIdentifier::String)
        ]),
        Type::union(vec![Type::int(), Type::string(), Type::int()])?
    );
    assert_eq!(
        union(vec![
            builtin(TypeIdentifier::Int),
            builtin(TypeIdentifier::String)
        ]),
        Type::union(vec![
            Type::int(),
            Type::union(vec![Type::int(), Type::string()])?
        ])?
    );
    Ok(())
}

#[test]
fn testUnionWithNestedNullTypeIsProperlyNullable() -> TestResult {
    let nested_union = Type::union(vec![Type::int(), Type::string(), Type::null()])?;
    let result = Type::union(vec![nested_union, Type::float()])?;
    let Type::Nullable(nullable) = &result else {
        panic!("expected a NullableType, got {result:?}");
    };
    let Type::Union(wrapped) = nullable.get_wrapped_type() else {
        panic!("expected a UnionType");
    };
    let types = wrapped.get_types();
    assert_eq!(types.len(), 3);
    let mut strings: Vec<String> = types.iter().map(ToString::to_string).collect();
    strings.sort();
    assert_eq!(strings, ["float", "int", "string"]);
    Ok(())
}

#[test]
fn testCannotCreateUnionWithStandaloneType() -> TestResult {
    let cases = [
        ("mixed", vec![Type::mixed(), Type::null()]),
        ("mixed", vec![Type::null(), Type::mixed()]),
        ("mixed", vec![Type::mixed()]),
        ("mixed", vec![Type::nullable(Type::mixed())?]),
        ("mixed", vec![Type::mixed(), Type::string()]),
        ("void", vec![Type::void(), Type::null()]),
    ];
    for (standalone_type, types) in cases {
        let e = Type::union(types).unwrap_err();
        assert_eq!(
            e.class(),
            "Symfony\\Component\\TypeInfo\\Exception\\InvalidArgumentException"
        );
        assert_eq!(
            e.message(),
            format!("Cannot create union with \"{standalone_type}\" standalone type.")
        );
    }
    Ok(())
}

#[test]
fn testCreateIntersection() -> TestResult {
    let expected = Type::Intersection(IntersectionType::new(vec![
        Type::Object(ObjectType::new("DateTime")),
        Type::Object(ObjectType::new(SELF)),
    ])?);
    assert_eq!(
        expected,
        Type::intersection(vec![Type::object_of("DateTime"), Type::object_of(SELF)])?
    );
    assert_eq!(
        expected,
        Type::intersection(vec![
            Type::object_of("DateTime"),
            Type::object_of(SELF),
            Type::object_of(SELF)
        ])?
    );
    assert_eq!(
        expected,
        Type::intersection(vec![
            Type::object_of("DateTime"),
            Type::intersection(vec![Type::object_of("DateTime"), Type::object_of(SELF)])?,
        ])?
    );
    Ok(())
}

#[test]
fn testCreateNullable() -> TestResult {
    let nullable = |t| Type::Nullable(NullableType::new(t).unwrap());
    let int_or_string = || {
        union(vec![
            builtin(TypeIdentifier::Int),
            builtin(TypeIdentifier::String),
        ])
    };
    assert_eq!(
        nullable(builtin(TypeIdentifier::Int)),
        Type::nullable(Type::int())?
    );
    assert_eq!(
        nullable(builtin(TypeIdentifier::Int)),
        Type::nullable(Type::nullable(Type::int())?)?
    );
    assert_eq!(
        builtin(TypeIdentifier::Mixed),
        Type::nullable(Type::mixed())?
    );
    assert_eq!(
        nullable(int_or_string()),
        Type::nullable(Type::union(vec![Type::int(), Type::string()])?)?
    );
    assert_eq!(
        nullable(int_or_string()),
        Type::nullable(Type::union(vec![
            Type::int(),
            Type::string(),
            Type::null()
        ])?)?
    );
    assert_eq!(
        nullable(int_or_string()),
        Type::union(vec![Type::nullable(Type::int())?, Type::string()])?
    );
    assert_eq!(
        nullable(int_or_string()),
        Type::union(vec![
            Type::nullable(Type::union(vec![Type::int(), Type::string()])?)?,
            Type::string()
        ])?
    );
    Ok(())
}

#[test]
fn testCreateArrayShape() -> TestResult {
    assert_eq!(
        Type::ArrayShape(ArrayShapeType::new(
            vec![(k("foo"), item(Type::bool(), true))],
            None,
            None
        )?),
        Type::array_shape(vec![(k("foo"), item(Type::bool(), true))], true, None, None)?
    );
    assert_eq!(
        Type::ArrayShape(ArrayShapeType::new(
            vec![(k("foo"), item(Type::bool(), false))],
            None,
            None
        )?),
        Type::array_shape(vec![(k("foo"), Type::bool().into())], true, None, None)?
    );
    assert_eq!(
        Type::ArrayShape(ArrayShapeType::new(
            vec![(k("foo"), item(Type::bool(), false))],
            Some(Type::array_key()),
            Some(Type::mixed()),
        )?),
        Type::array_shape(vec![(k("foo"), Type::bool().into())], false, None, None)?
    );
    assert_eq!(
        Type::ArrayShape(ArrayShapeType::new(
            vec![(k("foo"), item(Type::bool(), false))],
            Some(Type::string()),
            Some(Type::bool()),
        )?),
        Type::array_shape(
            vec![(k("foo"), Type::bool().into())],
            true,
            Some(Type::string()),
            Some(Type::bool())
        )?
    );
    Ok(())
}

#[test]
fn testCreateArrayShapeWithCallableKey() -> TestResult {
    let shape = ArrayShapeType::new(vec![(k("substr"), item(Type::string(), false))], None, None)?;
    assert_eq!(
        shape.as_collection().get_collection_key_type(),
        Type::string()
    );
    Ok(())
}

#[test]
fn testCreateObjectShape() {
    assert_eq!(
        Type::ObjectShape(ObjectShapeType::new(vec![(
            k("foo"),
            item(Type::bool(), true)
        )])),
        Type::object_shape(vec![(k("foo"), item(Type::bool(), true))])
    );
    assert_eq!(
        Type::ObjectShape(ObjectShapeType::new(vec![(
            k("foo"),
            item(Type::bool(), false)
        )])),
        Type::object_shape(vec![(k("foo"), Type::bool().into())])
    );
    assert_eq!(
        Type::ObjectShape(ObjectShapeType::new(vec![(
            k("substr"),
            item(Type::bool(), false)
        )])),
        Type::object_shape(vec![(k("substr"), Type::bool().into())])
    );
}

#[test]
fn testCreateArrayKey() -> TestResult {
    assert_eq!(
        Type::Union(UnionType::new(vec![Type::int(), Type::string()])?),
        Type::array_key()
    );
    Ok(())
}

/// `createFromValueProvider()`.
#[expect(
    clippy::too_many_lines,
    reason = "upstream's data provider, case by case"
)]
fn create_from_value_provider() -> Result<Vec<(Type, Value)>, Box<dyn std::error::Error>> {
    fixtures();
    let std_class = || StdClass::object(PhpArray::new());
    let date = || Value::new_object(GenericObject::new("DateTimeImmutable", PhpArray::new()));
    let generator = Generator::object(std::iter::once(Ok((Value::Int(0), s("string")))));
    Ok(vec![
        // builtin
        (Type::null(), Value::Null),
        (Type::true_type(), Value::Bool(true)),
        (Type::false_type(), Value::Bool(false)),
        (Type::int(), Value::Int(1)),
        (Type::float(), Value::Float(1.1)),
        (Type::string(), s("string")),
        (Type::callable(), Closure::object(|_| Value::Null)),
        (Type::resource(), Value::Resource(stream::temp_stream(b""))),
        // object
        (Type::object_of("DateTimeImmutable"), date()),
        (Type::object(), std_class()),
        (
            Type::list(Some(Type::object()))?,
            list(vec![std_class(), date()]),
        ),
        (Type::enum_of(DUMMY_ENUM, None)?, dummy_enum_one()),
        (
            Type::enum_of(DUMMY_BACKED_ENUM, None)?,
            dummy_backed_enum_one(),
        ),
        // collection
        (
            Type::array(Some(Type::mixed()), None, IsList::No)?,
            Value::Array(PhpArray::new()),
        ),
        (
            Type::list(Some(Type::int()))?,
            list(vec![Value::Int(1), Value::Int(2), Value::Int(3)]),
        ),
        (
            Type::dict(Some(Type::bool()))?,
            arr(&[(k("a"), Value::Bool(true)), (k("b"), Value::Bool(false))]),
        ),
        (
            Type::array(Some(Type::string()), None, IsList::No)?,
            arr(&[(i(1), s("foo")), (k("bar"), s("baz"))]),
        ),
        (
            Type::array(
                Some(Type::nullable(Type::bool())?),
                Some(Type::int()),
                IsList::No,
            )?,
            arr(&[
                (i(1), Value::Bool(true)),
                (i(2), Value::Null),
                (i(3), Value::Bool(false)),
            ]),
        ),
        (
            Type::collection(
                Type::object_of("ArrayIterator"),
                Some(Type::mixed()),
                Some(Type::array_key()),
                IsList::No,
            )?,
            Value::new_object(ArrayIterator::new(PhpArray::new())),
        ),
        (
            Type::collection(
                Type::object_of("Generator"),
                Some(Type::string()),
                Some(Type::int()),
                IsList::No,
            )?,
            generator,
        ),
        (
            Type::collection(Type::object_of(ARRAY_ACCESS_CLASS), None, None, IsList::No)?,
            instance(ARRAY_ACCESS_CLASS),
        ),
        // "count" is a function: a string key is never a callable
        (
            Type::dict(Some(Type::int()))?,
            arr(&[(k("count"), Value::Int(5))]),
        ),
        (
            Type::collection(
                Type::object_of("ArrayIterator"),
                Some(Type::int()),
                Some(Type::string()),
                IsList::No,
            )?,
            array_iterator("count", 5),
        ),
        (
            Type::collection(
                Type::object_of("Generator"),
                Some(Type::int()),
                Some(Type::object_of("DateTimeImmutable")),
                IsList::No,
            )?,
            Generator::object(std::iter::once(Ok((date(), Value::Int(1))))),
        ),
        (
            Type::collection(
                Type::object_of("Generator"),
                Some(Type::int()),
                Some(Type::bool()),
                IsList::No,
            )?,
            Generator::object(
                [(true, 1), (false, 2)]
                    .into_iter()
                    .map(|(key, value)| Ok((Value::Bool(key), Value::Int(value)))),
            ),
        ),
    ])
}

/// `new \ArrayIterator([$key => $value])`.
fn array_iterator(key: &str, value: i64) -> Value {
    let mut array = PhpArray::new();
    array.insert(key, Value::Int(value));
    Value::new_object(ArrayIterator::new(array))
}

/// `$value['self'] = &$value`: a php-value array holds no references, so
/// this one is nested deeper than the limit instead.
fn deeply_nested_array() -> Value {
    (0..600).fold(Value::Int(1), |inner, _| arr(&[(k("self"), inner)]))
}

#[track_caller]
fn assert_too_deep(value: &Value) {
    match Type::from_value(value) {
        Err(Exception::InvalidArgument(message)) => assert_eq!(
            message,
            "Cannot create a type from a value nested more than 512 levels deep, it may contain a reference cycle."
        ),
        other => panic!("expected an InvalidArgumentException, got {other:?}"),
    }
}

#[test]
fn testCreateFromSharedTraversable() -> TestResult {
    let value = array_iterator("foo", 1);
    let ty = Type::collection(
        Type::object_of("ArrayIterator"),
        Some(Type::int()),
        Some(Type::string()),
        IsList::No,
    )?;
    assert_eq!(
        Type::list(Some(ty))?,
        Type::from_value(&list(vec![value.clone(), value]))?
    );
    Ok(())
}

#[test]
fn testCannotCreateFromSelfReferencingArray() {
    assert_too_deep(&deeply_nested_array());
}

#[test]
fn testCannotCreateFromSelfReferencingTraversable() {
    let value = Entries::object("ArrayIterator", "Iterator", vec![]);
    Entries::of(&value).push(s("self"), value.clone());
    assert_too_deep(&value);
}

#[test]
fn testCannotCreateFromTraversableYieldingItselfAsKey() {
    let value = Entries::object("IteratorAggregate@anonymous", "IteratorAggregate", vec![]);
    Entries::of(&value).push(value.clone(), Value::Int(1));
    assert_too_deep(&value);
}

#[test]
fn testDepthIsResetAfterException() -> TestResult {
    assert_too_deep(&deeply_nested_array());
    assert_eq!(
        Type::list(Some(Type::int()))?,
        Type::from_value(&list(vec![Value::Int(1)]))?
    );
    Ok(())
}

#[test]
fn testCreateFromValue() -> TestResult {
    for (expected, value) in create_from_value_provider()? {
        assert_eq!(expected, Type::from_value(&value)?, "for {value:?}");
    }
    Ok(())
}
