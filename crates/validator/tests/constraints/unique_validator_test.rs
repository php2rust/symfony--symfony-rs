//! Port of UniqueValidatorTest.php. `getCallback`'s five notations of
//! `CallableClass::execute` are one Rust closure.
//!
//! Upstream: symfony/validator Tests/Constraints/UniqueValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::object::DateTime;
use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::object::{ArrayObject, GenericObject, StdClass};
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, PropertyInfo, Visibility,
};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::unique::{
    Unique, UniqueOptions, UniqueValidator, ValueNormalizer,
};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;
use symfony_clock::DatePoint;
use symfony_type_info::class_table::{self, ClassKind};

use crate::class_def::{ClassDef, getter};

const DUMMY_CLASS_ONE: &str = "Symfony\\Component\\Validator\\Tests\\Dummy\\DummyClassOne";
const MESSAGE: &str = "This collection should contain only unique elements.";

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(UniqueValidator))
}

fn list(values: impl IntoIterator<Item = Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

fn strings(values: &[&str]) -> Value {
    list(values.iter().map(|value| Value::from(*value)))
}

fn assoc(entries: &[(&str, Value)]) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(*key, value.clone());
    }
    Value::Array(array)
}

fn std_class(entries: &[(&str, Value)]) -> Value {
    let Value::Array(properties) = assoc(entries) else {
        unreachable!("assoc() gives an array");
    };
    Value::new_object(StdClass::from_array(properties))
}

fn empty_object() -> Value {
    std_class(&[])
}

/// `new DummyClassOne()` with `$code` set.
fn dummy_class_one(code: &str) -> Value {
    let mut properties = PhpArray::new();
    properties.insert("code", Value::from(code));
    properties.insert("email", Value::Null);
    properties.insert("dummyClassTwo", Value::Null);
    Value::new_object(GenericObject::new(DUMMY_CLASS_ONE, properties))
}

fn property(value: &Value, name: &str) -> Value {
    match value {
        Value::Object(object) => object.property(name.as_bytes()).unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

/// `CallableClass::execute(\stdClass $object)`: `[$object->name,
/// $object->email]`.
fn callable_class_execute() -> ValueNormalizer {
    ValueNormalizer::new(|object| Ok(list([property(object, "name"), property(object, "email")])))
}

/// `self::normalizeDummyClassOne(DummyClassOne $obj)`: `['code' =>
/// $obj->code]`.
fn normalize_dummy_class_one() -> ValueNormalizer {
    ValueNormalizer::new(|object| Ok(assoc(&[("code", property(object, "code"))])))
}

/// `mb_strtolower($item)` on the ASCII strings of the tests.
fn lowercase() -> ValueNormalizer {
    ValueNormalizer::new(|item| {
        let string = item.to_php_string().unwrap_or_default();
        Ok(Value::from(
            String::from_utf8_lossy(string.as_bytes())
                .to_lowercase()
                .as_str(),
        ))
    })
}

/// `fields: $fields`.
fn fields(names: &[&str]) -> UniqueOptions {
    UniqueOptions {
        fields: Some(strings(names)),
        ..UniqueOptions::default()
    }
}

/// `new class { ... }`: an anonymous class with public properties.
fn public_object(properties: &[(&str, Value)]) -> Value {
    let Value::Array(properties) = assoc(properties) else {
        unreachable!("assoc() gives an array");
    };
    Value::new_object(GenericObject::new("class@anonymous", properties))
}

/// `new class { public $fieldA = $value; }`.
fn field_a(value: Value) -> Value {
    public_object(&[("fieldA", value)])
}

/// `['fieldB' => $value]`.
fn nested_b(value: i64) -> Value {
    assoc(&[("fieldB", Value::Int(value))])
}

/// An anonymous class with the private property `name`, with a getter when
/// `getter` names one, and with other public properties.
fn private_object(
    class: &str,
    name: &'static str,
    value: i64,
    getter_name: Option<&str>,
    public: &[(&str, Value)],
) -> Value {
    let mut info = ClassInfo::new(class);
    let property = |name: &str, visibility| PropertyInfo {
        class: class.to_owned(),
        visibility,
        ..PropertyInfo::new(name)
    };
    info.properties.push(property(name, Visibility::Private));
    for (public, _) in public {
        info.properties.push(property(public, Visibility::Public));
    }
    if let Some(getter_name) = getter_name {
        info.methods.push(MethodInfo {
            class: class.to_owned(),
            ..MethodInfo::new(getter_name)
        });
    }
    class_table::declare(info, ClassKind::Class);

    let mut definition = ClassDef::of(class);
    if let Some(getter_name) = getter_name {
        definition = definition.body(getter_name, getter(name));
    }
    let object = match definition.new_object(&[]) {
        Ok(object) => object,
        Err(error) => panic!("{error:?}"),
    };
    if let Some(store) = object.property_store() {
        store.set(name, Value::Int(value));
        for (public, value) in public {
            store.set(public, value.clone());
        }
    }
    Value::Object(object)
}

/// `new class { private int $fieldB = $value; public function getFieldB() }`.
fn private_field_b(value: i64) -> Value {
    private_object(
        "class@anonymous-field-b",
        "fieldB",
        value,
        Some("getFieldB"),
        &[],
    )
}

fn unique(options: UniqueOptions) -> Unique {
    Unique::new(options)
}

fn my_message(options: UniqueOptions) -> Unique {
    unique(UniqueOptions {
        message: Some("myMessage".to_owned()),
        ..options
    })
}

#[test]
fn testExpectsUniqueConstraintCompatibleType() {
    let mut test = test_case();
    let result = test.validate(&Value::from(""), &unique(UniqueOptions::default()));
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
    ));
}

#[test]
#[expect(clippy::too_many_lines, reason = "upstream's data provider")]
fn testValidValues() -> Result<(), Error> {
    let values = [
        // null
        list([Value::Null]),
        // empty array
        list([]),
        // single integer
        list([Value::Int(5)]),
        // single string
        strings(&["a"]),
        // single object
        list([empty_object()]),
        // unique booleans
        list([Value::Bool(true), Value::Bool(false)]),
        // unique integers
        list((1..=6).map(Value::Int)),
        // unique floats
        list([Value::Float(0.1), Value::Float(0.2), Value::Float(0.3)]),
        // strict scalar types
        list([
            Value::Int(0),
            Value::from("0"),
            Value::Float(0.0),
            Value::Bool(false),
            Value::Null,
            Value::from(""),
            Value::Int(1),
            Value::from("1"),
            Value::Float(1.0),
            Value::Bool(true),
            Value::from("01"),
            Value::from("+1"),
            Value::from("1.0"),
            Value::from("s1"),
        ]),
        // special floats
        list([f64::NAN, f64::NAN, f64::INFINITY, f64::NEG_INFINITY].map(Value::Float)),
        // unique strings
        strings(&["a", "b", "c"]),
        // unique arrays
        list([
            list([Value::Int(1), Value::Int(2)]),
            list([Value::Int(2), Value::Int(4)]),
            list([Value::Int(4), Value::Int(6)]),
        ]),
        // arrays with keys in another order
        list([
            assoc(&[("a", Value::Int(1)), ("b", Value::Int(2))]),
            assoc(&[("b", Value::Int(2)), ("a", Value::Int(1))]),
        ]),
        // arrays with values of another type
        list(
            [
                Value::Int(1),
                Value::from("1"),
                Value::Float(1.0),
                Value::Bool(true),
                list([Value::Int(1)]),
                Value::Int(0),
                Value::Null,
                Value::Bool(false),
                Value::from(""),
            ]
            .map(|value| list([value])),
        ),
        // arrays with keys of another type
        list([
            Value::Array(PhpArray::from_iter([(1_i64, Value::from("a"))])),
            assoc(&[("01", Value::from("a"))]),
            assoc(&[("1.0", Value::from("a"))]),
            assoc(&[("", Value::from("a"))]),
        ]),
        // arrays that nest their values differently
        list([
            list([Value::Int(1), Value::Int(2)]),
            list([list([Value::Int(1), Value::Int(2)])]),
            list([list([Value::Int(1)]), Value::Int(2)]),
            list([Value::Int(1), list([Value::Int(2)])]),
            list([Value::from("i:1;"), Value::Int(2)]),
            list([Value::from("[i:0;i:1;]")]),
        ]),
        // arrays with special floats
        list(
            [f64::NAN, f64::NAN, f64::INFINITY, f64::NEG_INFINITY]
                .map(|float| list([Value::Float(float)])),
        ),
        // unique objects
        list([empty_object(), empty_object()]),
        // unique objects in arrays
        list([list([empty_object()]), list([empty_object()])]),
    ];
    for value in values {
        let mut test = test_case();
        test.validate(&value, &unique(UniqueOptions::default()))?;
        test.assert_no_violation();
    }

    let with_fields = [
        // unique objects public field
        (
            [field_a(Value::Int(1)), field_a(Value::Int(2))].to_vec(),
            "fieldA",
        ),
        // unique objects private field
        (vec![private_field_b(1), private_field_b(2)], "fieldB"),
        // unique objects property path field
        (
            vec![field_a(nested_b(1)), field_a(nested_b(2))],
            "fieldA[fieldB]",
        ),
        // mixed objects and arrays
        (
            vec![
                private_field_b(1),
                public_object(&[("fieldB", Value::Int(2))]),
                assoc(&[("fieldB", Value::Int(3))]),
            ],
            "fieldB",
        ),
    ];
    for (values, field) in with_fields {
        let mut test = test_case();
        test.validate(&list(values), &unique(fields(&[field])))?;
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testInvalidValues() -> Result<(), Error> {
    let object = empty_object();
    // ['a' => [1, null, $last], 2 => [true, 0.5]]
    let nested = |last: &str| {
        let mut array = PhpArray::new();
        array.insert("a", list([Value::Int(1), Value::Null, Value::from(last)]));
        array.insert(2_i64, list([Value::Bool(true), Value::Float(0.5)]));
        Value::Array(array)
    };
    let cases = [
        // not unique booleans
        (
            list([Value::Bool(true), Value::Bool(true)]),
            Value::from("true"),
        ),
        // integer after numeric string
        (
            list([Value::from("1"), Value::Int(1), Value::Int(1)]),
            Value::Int(1),
        ),
        // numeric string after integer
        (
            list([Value::Int(1), Value::from("1"), Value::from("1")]),
            Value::from("\"1\""),
        ),
        // signed zero
        (
            list([Value::Float(0.0), Value::Float(-0.0)]),
            Value::from("-0"),
        ),
        // not unique integers
        (list([1, 2, 3, 3].map(Value::Int)), Value::Int(3)),
        // not unique floats
        (
            list([Value::Float(0.1), Value::Float(0.2), Value::Float(0.1)]),
            Value::Float(0.1),
        ),
        // not unique string
        (strings(&["a", "b", "a"]), Value::from("\"a\"")),
        // not unique arrays
        (
            list([
                list([Value::Int(1), Value::Int(1)]),
                list([Value::Int(2), Value::Int(3)]),
                list([Value::Int(1), Value::Int(1)]),
            ]),
            Value::from("array"),
        ),
        // not unique nested arrays
        (
            list([nested("b"), nested("c"), nested("b")]),
            Value::from("array"),
        ),
        // signed zero in arrays
        (
            list([list([Value::Float(0.0)]), list([Value::Float(-0.0)])]),
            Value::from("array"),
        ),
        // not unique objects
        (
            list([object.clone(), object.clone()]),
            Value::from("object"),
        ),
        // not unique objects in arrays
        (
            list([
                list([object.clone()]),
                list([empty_object()]),
                list([object]),
            ]),
            Value::from("array"),
        ),
    ];
    for (value, expected_message_param) in cases {
        let mut test = test_case();
        test.validate(&value, &my_message(UniqueOptions::default()))?;
        test.build_violation("myMessage")
            .set_parameter("{{ value }}", expected_message_param)
            .set_code(Unique::IS_NOT_UNIQUE)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testExpectsUniqueObjectsCreatedByTheNormalizer() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &list([1, 2, 3].map(Value::Int)),
        &unique(UniqueOptions {
            normalizer: Some(ValueNormalizer::new(|_| Ok(list([empty_object()])))),
            ..UniqueOptions::default()
        }),
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testExpectsUniqueElementsInLargeCollection() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &list((1..=100_000).map(|id| assoc(&[("id", Value::Int(id))]))),
        &unique(UniqueOptions::default()),
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testInvalidValueNamed() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &list([1, 2, 3, 3].map(Value::Int)),
        &my_message(UniqueOptions::default()),
    )?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "3")
        .set_code(Unique::IS_NOT_UNIQUE)
        .assert_raised();
    Ok(())
}

/// `getCallback`: the five notations of the same callable.
const CALLBACK_NOTATIONS: usize = 5;

#[test]
fn testExpectsUniqueObjects() -> Result<(), Error> {
    for _ in 0..CALLBACK_NOTATIONS {
        let value = list([
            std_class(&[("name", "Foo".into()), ("email", "foo@email.com".into())]),
            std_class(&[("name", "Foo".into()), ("email", "foobar@email.com".into())]),
            std_class(&[("name", "Bar".into()), ("email", "foo@email.com".into())]),
        ]);
        let mut test = test_case();
        test.validate(
            &value,
            &unique(UniqueOptions {
                normalizer: Some(callable_class_execute()),
                ..UniqueOptions::default()
            }),
        )?;
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testExpectsNonUniqueObjects() -> Result<(), Error> {
    for _ in 0..CALLBACK_NOTATIONS {
        let value = list([
            std_class(&[("name", "Foo".into()), ("email", "bar@email.com".into())]),
            std_class(&[("name", "Foo".into()), ("email", "foo@email.com".into())]),
            std_class(&[("name", "Foo".into()), ("email", "foo@email.com".into())]),
        ]);
        let mut test = test_case();
        test.validate(
            &value,
            &my_message(UniqueOptions {
                normalizer: Some(callable_class_execute()),
                ..UniqueOptions::default()
            }),
        )?;
        test.build_violation("myMessage")
            .set_parameter("{{ value }}", "array")
            .set_code(Unique::IS_NOT_UNIQUE)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testExpectsInvalidNonStrictComparison() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &list([
            Value::Int(1),
            Value::from("1"),
            Value::Float(1.0),
            Value::from("1.0"),
        ]),
        &my_message(UniqueOptions {
            normalizer: Some(ValueNormalizer::intval()),
            ..UniqueOptions::default()
        }),
    )?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "1")
        .set_code(Unique::IS_NOT_UNIQUE)
        .assert_raised();
    Ok(())
}

#[test]
fn testExpectsValidNonStrictComparison() -> Result<(), Error> {
    let callback = ValueNormalizer::new(|item| {
        Ok(Value::Int(php2rs_compatibility_tools::value::ops::to_int(
            item,
        )))
    });
    let mut test = test_case();
    test.validate(
        &list([
            Value::Int(1),
            Value::from("2"),
            Value::Int(3),
            Value::from("4.0"),
        ]),
        &unique(UniqueOptions {
            normalizer: Some(callback),
            ..UniqueOptions::default()
        }),
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testExpectsInvalidCaseInsensitiveComparison() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &strings(&["Hello", "hello", "HELLO", "hellO"]),
        &my_message(UniqueOptions {
            normalizer: Some(lowercase()),
            ..UniqueOptions::default()
        }),
    )?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "\"hello\"")
        .set_code(Unique::IS_NOT_UNIQUE)
        .assert_raised();
    Ok(())
}

#[test]
fn testExpectsValidCaseInsensitiveComparison() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &strings(&["Hello", "World"]),
        &unique(UniqueOptions {
            normalizer: Some(lowercase()),
            ..UniqueOptions::default()
        }),
    )?;
    test.assert_no_violation();
    Ok(())
}

fn id_values() -> Value {
    list([
        assoc(&[("value", Value::Int(5))]),
        assoc(&[("id", Value::Int(1)), ("value", Value::Int(6))]),
    ])
}

#[test]
fn testCollectionFieldsAreOptional() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &id_values(),
        &unique(UniqueOptions {
            fields: Some(Value::from("id")),
            ..UniqueOptions::default()
        }),
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testCollectionFieldNamesMustBeString() {
    let cases = [
        ("stdClass", empty_object()),
        ("int", Value::Int(2)),
        ("bool", Value::Bool(false)),
    ];
    for (r#type, field) in cases {
        let mut test = test_case();
        let result = test.validate(
            &id_values(),
            &unique(UniqueOptions {
                fields: Some(list([field])),
                ..UniqueOptions::default()
            }),
        );
        let Err(error) = result else {
            panic!("expected an UnexpectedTypeException for {type}");
        };
        assert!(matches!(error.class, Class::UnexpectedType));
        assert!(
            error.message.contains(&format!(
                "Expected argument of type \"string\", \"{type}\" given"
            )),
            "{}",
            error.message
        );
    }
}

#[test]
fn testValidCollectionValues() -> Result<(), Error> {
    let cases = [
        // unique empty item
        list([
            assoc(&[("field", Value::Int(1))]),
            assoc(&[("field", Value::Int(2))]),
            list([]),
        ]),
        // unique non-array item
        list([
            assoc(&[("field", Value::Int(1))]),
            assoc(&[("field", Value::Int(2))]),
            Value::from(""),
            Value::Int(1),
            Value::Null,
        ]),
    ];
    for value in cases {
        let mut test = test_case();
        test.validate(
            &value,
            &unique(UniqueOptions {
                fields: Some(strings(&["field"])),
                ..UniqueOptions::default()
            }),
        )?;
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testInvalidCollectionValues() -> Result<(), Error> {
    let cases = [
        // unique string
        (
            list([
                assoc(&[("lang", "eng".into()), ("translation", "hi".into())]),
                assoc(&[("lang", "eng".into()), ("translation", "hello".into())]),
            ]),
            strings(&["lang"]),
            "array",
        ),
        // unique floats
        (
            list([
                assoc(&[
                    ("latitude", Value::Float(51.509_865)),
                    ("longitude", Value::Float(-0.118_092)),
                    ("poi", "capital".into()),
                ]),
                assoc(&[
                    ("latitude", Value::Float(52.520_008)),
                    ("longitude", Value::Float(13.404_954)),
                ]),
                assoc(&[
                    ("latitude", Value::Float(51.509_865)),
                    ("longitude", Value::Float(-0.118_092)),
                ]),
            ]),
            strings(&["latitude", "longitude"]),
            "array",
        ),
        // unique int
        (
            list([
                assoc(&[("id", Value::Int(1)), ("email", "bar@email.com".into())]),
                assoc(&[("id", Value::Int(1)), ("email", "foo@email.com".into())]),
            ]),
            strings(&["id"]),
            "array",
        ),
        // unique null
        (list([Value::Null, Value::Null]), list([]), "null"),
        // unique field null
        (
            list([
                assoc(&[("nullField", Value::Null)]),
                assoc(&[("nullField", Value::Null)]),
            ]),
            strings(&["nullField"]),
            "array",
        ),
        // unique object string
        (
            list([
                std_class(&[("lang", "eng".into()), ("translation", "hi".into())]),
                std_class(&[("lang", "eng".into()), ("translation", "hello".into())]),
            ]),
            strings(&["lang"]),
            "array",
        ),
        // unique objects public field
        (
            list([field_a(Value::Int(1)), field_a(Value::Int(1))]),
            strings(&["fieldA"]),
            "array",
        ),
        // unique objects property path field
        (
            list([field_a(nested_b(1)), field_a(nested_b(1))]),
            strings(&["fieldA[fieldB]"]),
            "array",
        ),
        // unique objects private field
        (
            list([private_field_b(1), private_field_b(1)]),
            strings(&["fieldB"]),
            "array",
        ),
        // mixed objects and arrays
        (
            list([
                private_field_b(1),
                public_object(&[("fieldB", Value::Int(1))]),
                nested_b(1),
            ]),
            strings(&["fieldB"]),
            "array",
        ),
    ];
    for (value, fields, expected_message_param) in cases {
        let mut test = test_case();
        test.validate(
            &value,
            &my_message(UniqueOptions {
                fields: Some(fields),
                ..UniqueOptions::default()
            }),
        )?;
        test.build_violation("myMessage")
            .set_parameter("{{ value }}", expected_message_param)
            .set_code(Unique::IS_NOT_UNIQUE)
            .assert_raised();
    }
    Ok(())
}

fn dummies(codes: &[&str]) -> Value {
    list(codes.iter().map(|code| dummy_class_one(code)))
}

fn by_code(error_path: Option<&str>, stop_on_first_error: Option<bool>) -> Unique {
    unique(UniqueOptions {
        normalizer: Some(normalize_dummy_class_one()),
        fields: Some(Value::from("code")),
        error_path: error_path.map(str::to_owned),
        stop_on_first_error,
        ..UniqueOptions::default()
    })
}

#[test]
fn testArrayOfObjectsUnique() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&dummies(&["1", "2", "3"]), &by_code(None, None))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testErrorPath() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&dummies(&["a1", "a2", "a1"]), &by_code(Some("code"), None))?;
    test.build_violation(MESSAGE)
        .set_parameter("{{ value }}", "array")
        .set_code(Unique::IS_NOT_UNIQUE)
        .at_path("property.path[2].code")
        .assert_raised();
    Ok(())
}

#[test]
fn testErrorPathWithIteratorAggregate() -> Result<(), Error> {
    let Value::Array(array) = dummies(&["a1", "a2", "a1"]) else {
        unreachable!("dummies() gives an array");
    };
    let mut test = test_case();
    test.validate(
        &Value::new_object(ArrayObject::new(array)),
        &by_code(Some("code"), None),
    )?;
    test.build_violation(MESSAGE)
        .set_parameter("{{ value }}", "array")
        .set_code(Unique::IS_NOT_UNIQUE)
        .at_path("property.path[2].code")
        .assert_raised();
    Ok(())
}

#[test]
fn testErrorPathWithNonList() -> Result<(), Error> {
    let value = assoc(&[
        ("a", dummy_class_one("a1")),
        ("b", dummy_class_one("a2")),
        ("c", dummy_class_one("a1")),
    ]);
    let mut test = test_case();
    test.validate(&value, &by_code(Some("code"), None))?;
    test.build_violation(MESSAGE)
        .set_parameter("{{ value }}", "array")
        .set_code(Unique::IS_NOT_UNIQUE)
        .at_path("property.path[c].code")
        .assert_raised();
    Ok(())
}

#[test]
fn testWithoutStopOnFirstError() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &strings(&["a1", "a2", "a1", "a1", "a2"]),
        &unique(UniqueOptions {
            stop_on_first_error: Some(false),
            ..UniqueOptions::default()
        }),
    )?;
    test.build_violation(MESSAGE)
        .set_parameter("{{ value }}", "\"a1\"")
        .set_code(Unique::IS_NOT_UNIQUE)
        .at_path("property.path[2]")
        .build_next_violation(MESSAGE)
        .set_parameter("{{ value }}", "\"a1\"")
        .set_code(Unique::IS_NOT_UNIQUE)
        .at_path("property.path[3]")
        .build_next_violation(MESSAGE)
        .set_parameter("{{ value }}", "\"a2\"")
        .set_code(Unique::IS_NOT_UNIQUE)
        .at_path("property.path[4]")
        .assert_raised();
    Ok(())
}

#[test]
fn testWithoutStopOnFirstErrorWithErrorPath() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &dummies(&["a1", "a2", "a1", "a1", "a2"]),
        &by_code(Some("code"), Some(false)),
    )?;
    test.build_violation(MESSAGE)
        .set_parameter("{{ value }}", "array")
        .set_code(Unique::IS_NOT_UNIQUE)
        .at_path("property.path[2].code")
        .build_next_violation(MESSAGE)
        .set_parameter("{{ value }}", "array")
        .set_code(Unique::IS_NOT_UNIQUE)
        .at_path("property.path[3].code")
        .build_next_violation(MESSAGE)
        .set_parameter("{{ value }}", "array")
        .set_code(Unique::IS_NOT_UNIQUE)
        .at_path("property.path[4].code")
        .assert_raised();
    Ok(())
}

#[test]
fn testCollectionObjectFieldsAreOptional() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &list([
            public_object(&[("value", Value::Int(5))]),
            public_object(&[("id", Value::Int(1)), ("value", Value::Int(5))]),
        ]),
        &unique(UniqueOptions {
            fields: Some(Value::from("id")),
            ..UniqueOptions::default()
        }),
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testCollectionObjectPrivateFieldsAreOptional() -> Result<(), Error> {
    let public = [("value", Value::Int(5))];
    let mut test = test_case();
    test.validate(
        &list([
            private_object("class@anonymous-id", "id", 2, None, &public),
            private_object("class@anonymous-id-getter", "id", 2, Some("getId"), &public),
        ]),
        &unique(UniqueOptions {
            fields: Some(Value::from("id")),
            ..UniqueOptions::default()
        }),
    )?;
    test.assert_no_violation();
    Ok(())
}

fn zone(name: &str) -> DateTimeZone {
    match DateTimeZone::new(name) {
        Ok(zone) => zone,
        Err(error) => panic!("{error:?}"),
    }
}

/// `new \DateTimeImmutable($text, new \DateTimeZone($zone))`.
fn date_in(text: &str, zone_name: Option<&str>) -> DateTimeImmutable {
    match DateTimeImmutable::new(text, zone_name.map(zone).as_ref()) {
        Ok(date) => date,
        Err(error) => panic!("{error:?}"),
    }
}

fn immutable(text: &str) -> Value {
    Value::new_object(date_in(text, None))
}

/// `new DatePoint($text, new \DateTimeZone($zone))`.
fn date_point(text: &str, zone_name: Option<&str>) -> Value {
    match DatePoint::new(text, zone_name.map(zone).as_ref(), None) {
        Ok(date) => Value::new_object(date),
        Err(error) => panic!("{error:?}"),
    }
}

/// `getEqualDateTimes()`.
fn equal_date_times() -> [(Value, Value); 3] {
    [
        // same class
        (
            immutable("2026-05-04 10:00:00"),
            immutable("2026-05-04 10:00:00"),
        ),
        // different classes
        (
            DateTime::object(date_in("2026-05-04 10:00:00 UTC", None)),
            date_point("2026-05-04 10:00:00 UTC", None),
        ),
        // different timezones
        (
            Value::new_object(date_in("2026-05-04 10:00:00", Some("UTC"))),
            date_point("2026-05-04 12:00:00", Some("Europe/Paris")),
        ),
    ]
}

/// Validates `[$wrap($date1), $wrap($date2)]` for each pair of equal dates
/// and asserts the violation.
fn assert_equal_dates_are_not_unique(
    wrap: impl Fn(Value) -> Value,
    options: &UniqueOptions,
    formatted: &str,
) -> Result<(), Error> {
    for (date1, date2) in equal_date_times() {
        let mut test = test_case();
        test.validate(
            &list([wrap(date1), wrap(date2)]),
            &my_message(options.clone()),
        )?;
        test.build_violation("myMessage")
            .set_parameter("{{ value }}", formatted)
            .set_code(Unique::IS_NOT_UNIQUE)
            .assert_raised();
    }
    Ok(())
}

/// `['room' => 'A', 'startsAt' => $date]`.
fn booking(date: Value) -> [(&'static str, Value); 2] {
    [("room", Value::from("A")), ("startsAt", date)]
}

#[test]
fn testEqualDateTimesAreNotUnique() -> Result<(), Error> {
    assert_equal_dates_are_not_unique(|date| date, &UniqueOptions::default(), "object")
}

#[test]
fn testEqualDateTimesInArrayFieldsAreNotUnique() -> Result<(), Error> {
    assert_equal_dates_are_not_unique(
        |date| assoc(&booking(date)),
        &fields(&["room", "startsAt"]),
        "array",
    )
}

#[test]
fn testEqualDateTimesInNestedArraysAreNotUnique() -> Result<(), Error> {
    assert_equal_dates_are_not_unique(
        |date| list([Value::from("A"), assoc(&[("startsAt", date)])]),
        &UniqueOptions::default(),
        "array",
    )
}

#[test]
fn testEqualDateTimesInObjectFieldsAreNotUnique() -> Result<(), Error> {
    assert_equal_dates_are_not_unique(
        |date| std_class(&booking(date)),
        &fields(&["room", "startsAt"]),
        "array",
    )
}

/// `getDistinctDateTimes()`.
fn distinct_date_times() -> [(Value, Value); 5] {
    [
        // different seconds
        (
            immutable("2026-05-04 10:00:00 UTC"),
            immutable("2026-05-04 10:00:01 UTC"),
        ),
        // different microseconds
        (
            immutable("2026-05-04 10:00:00 UTC"),
            immutable("2026-05-04 10:00:00.000001 UTC"),
        ),
        // same wall time in different timezones
        (
            Value::new_object(date_in("2026-05-04 10:00:00", Some("UTC"))),
            Value::new_object(date_in("2026-05-04 10:00:00", Some("Europe/Paris"))),
        ),
        // date and integer (DateTimeImmutable::createFromTimestamp(1))
        (immutable("@1"), Value::Int(1)),
        // integer and date
        (Value::Int(1), immutable("@1")),
    ]
}

#[test]
fn testDistinctDateTimesAreUnique() -> Result<(), Error> {
    for pair in distinct_date_times() {
        let mut test = test_case();
        test.validate(
            &list(<[Value; 2]>::from(pair)),
            &unique(UniqueOptions::default()),
        )?;
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testDistinctDateTimesInFieldsAreUnique() -> Result<(), Error> {
    for (value1, value2) in distinct_date_times() {
        let mut test = test_case();
        test.validate(
            &list([assoc(&booking(value1)), std_class(&booking(value2))]),
            &unique(fields(&["room", "startsAt"])),
        )?;
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testFieldsBesideEqualDateTimesAreComparedStrictly() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &list([
            assoc(&[
                ("room", Value::Int(1)),
                ("startsAt", immutable("2026-05-04 10:00:00 UTC")),
            ]),
            assoc(&[
                ("room", Value::from("1")),
                ("startsAt", date_point("2026-05-04 10:00:00 UTC", None)),
            ]),
        ]),
        &unique(fields(&["room", "startsAt"])),
    )?;
    test.assert_no_violation();
    Ok(())
}
