//! `PropertyAccessorWildcardTest.php` at symfony/property-access. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: symfony/property-access Tests/PropertyAccessorWildcardTest.php

use php2rs_compatibility_tools::value::object::{ArrayObject, StdClass};
use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_property_access::exception::Class;
use php2rs_rustfony_property_access::{
    Error, PathArg, PropertyAccess, PropertyAccessor, PropertyAccessorInterface,
};

use crate::fixtures::{ClassDef, NS, array, list, method, non_traversable_array_object, s};

fn set_up() -> PropertyAccessor {
    PropertyAccess::create_property_accessor_builder()
        .enable_wildcard_reads()
        .get_property_accessor()
}

fn p(path: &str) -> PathArg<'_> {
    PathArg::String(path)
}

fn strings(values: &[&str]) -> Value {
    let values: Vec<Value> = values.iter().map(|v| s(v)).collect();
    list(&values)
}

fn job(title: &str) -> Value {
    array(&[("title", s(title))])
}

fn name(name: &str) -> Value {
    array(&[("name", s(name))])
}

/// `self::PEOPLE`.
fn people() -> Value {
    list(&[
        array(&[
            ("name", s("Ada")),
            ("languages", strings(&["English", "French"])),
            ("jobs", list(&[job("programmer"), job("writer")])),
        ]),
        array(&[
            ("name", s("Grace")),
            ("languages", strings(&["English"])),
            ("jobs", list(&[job("computer scientist")])),
        ]),
    ])
}

#[track_caller]
fn assert_value(expected: &Value, accessor: &PropertyAccessor, data: &Value, path: &str) {
    let actual = accessor.get_value(data, p(path)).unwrap();
    assert!(expected.identical(&actual), "{path}: {actual:?}");
}

#[track_caller]
fn assert_error<T: std::fmt::Debug>(result: Result<T, Error>, class: &Class) -> String {
    let error = result.unwrap_err();
    assert_eq!(*class, error.class);
    error.message
}

#[test]
fn testWildcardsAreDisabledByDefault() {
    let accessor = PropertyAccess::create_property_accessor();

    assert_value(&s("star"), &accessor, &array(&[("*", s("star"))]), "[*]");
    assert_value(
        &s("escaped"),
        &accessor,
        &array(&[("\\*", s("escaped"))]),
        "[\\*]",
    );
}

#[test]
fn testWildcardPathIsWritableByDefault() {
    let accessor = PropertyAccess::create_property_accessor();
    let mut data = Value::Array(PhpArray::new());
    accessor.set_value(&mut data, p("[*]"), s("star")).unwrap();

    assert!(array(&[("*", s("star"))]).identical(&data));
    assert!(accessor.is_writable(&data, p("[*]")).unwrap());
}

#[test]
fn testGetValue() {
    for (path, expected) in [
        // one entry per element
        ("[*][name]", strings(&["Ada", "Grace"])),
        // nested arrays are kept nested
        (
            "[*][languages]",
            list(&[strings(&["English", "French"]), strings(&["English"])]),
        ),
        // chained wildcards nest
        (
            "[*][jobs][*][title]",
            list(&[
                strings(&["programmer", "writer"]),
                strings(&["computer scientist"]),
            ]),
        ),
        // a trailing wildcard returns the elements
        ("[0][jobs][*]", list(&[job("programmer"), job("writer")])),
        // a wildcard on a nested collection
        ("[0][jobs][*][title]", strings(&["programmer", "writer"])),
    ] {
        assert_value(&expected, &set_up(), &people(), path);
    }
}

#[test]
fn testTheResultShapeDoesNotDependOnTheData() {
    let tags = |tags: Value| array(&[("tags", tags)]);
    let lists = list(&[tags(strings(&["a", "b"])), tags(strings(&["c"]))]);
    let mixed = list(&[tags(strings(&["a", "b"])), tags(s("c"))]);

    assert_value(
        &list(&[strings(&["a", "b"]), strings(&["c"])]),
        &set_up(),
        &lists,
        "[*][tags]",
    );
    assert_value(
        &list(&[strings(&["a", "b"]), s("c")]),
        &set_up(),
        &mixed,
        "[*][tags]",
    );
}

#[test]
fn testGetValueKeepsTheIterationOrderAndDropsTheKeys() {
    let people = array(&[("ada", name("Ada")), ("grace", name("Grace"))]);

    assert_value(&strings(&["Ada", "Grace"]), &set_up(), &people, "[*][name]");
}

#[test]
fn testGetValueReadsPropertiesAfterTheWildcard() {
    let person = |value: &str| {
        let mut properties = PhpArray::new();
        properties.insert("name", s(value));
        StdClass::object(properties)
    };
    let people = list(&[person("Ada"), person("Grace")]);

    assert_value(&strings(&["Ada", "Grace"]), &set_up(), &people, "[*].name");
}

fn two_names() -> PhpArray {
    PhpArray::list([name("Ada"), name("Grace")])
}

#[test]
fn testGetValueFromArrayObject() {
    let people = Value::new_object(ArrayObject::new(two_names()));

    assert_value(&strings(&["Ada", "Grace"]), &set_up(), &people, "[*][name]");
}

#[test]
fn testGetValueFromTraversableWithoutArrayAccess() {
    let info =
        ClassInfo::new("IteratorAggregate@anonymous\0PropertyAccessorWildcardTest.php:129$0")
            .implements("IteratorAggregate")
            .implements("Traversable")
            .method(method("getIterator(): \\Iterator"));
    let people = ClassDef::new(info)
        .body("getIterator", |_, _| {
            Ok(Value::new_object(
                php2rs_compatibility_tools::value::object::ArrayIterator::new(two_names()),
            ))
        })
        .value(&[]);

    assert_value(&strings(&["Ada", "Grace"]), &set_up(), &people, "[*][name]");
}

#[test]
fn testGetValueFromNonIterableValueThrows() {
    let people = non_traversable_array_object().value(&[people()]);

    assert_eq!(
        format!(
            "Cannot expand the wildcard in path \"[*][name]\" because the value of type \"{NS}NonTraversableArrayObject\" is not iterable."
        ),
        assert_error(
            set_up().get_value(&people, p("[*][name]")),
            &Class::NoSuchIndex
        )
    );
}

#[test]
fn testGetValueFromEmptyCollection() {
    let empty = Value::Array(PhpArray::new());
    assert_value(&empty, &set_up(), &empty, "[*][name]");
}

fn people_with_a_missing_name() -> Value {
    list(&[name("Ada"), array(&[("nickname", s("Amazing Grace"))])])
}

#[test]
fn testGetValueWithAMissingIndexUnderTheWildcard() {
    assert_value(
        &list(&[s("Ada"), Value::Null]),
        &set_up(),
        &people_with_a_missing_name(),
        "[*][name]",
    );
}

#[test]
fn testGetValueWithAMissingIndexUnderTheWildcardThrowsWhenConfiguredTo() {
    let accessor = PropertyAccess::create_property_accessor_builder()
        .enable_wildcard_reads()
        .enable_exception_on_invalid_index()
        .get_property_accessor();

    assert_error(
        accessor.get_value(&people_with_a_missing_name(), p("[*][name]")),
        &Class::NoSuchIndex,
    );
}

#[test]
fn testGetValueThroughAScalarUnderTheWildcardThrows() {
    assert_error(
        set_up().get_value(&people(), p("[*][name][first]")),
        &Class::UnexpectedType,
    );
}

#[test]
fn testGetValueOfAnEscapedWildcard() {
    let star = |value: &str| array(&[("*", s(value))]);

    assert_value(&s("star"), &set_up(), &star("star"), "[\\*]");
    assert_value(
        &strings(&["star", "asterisk"]),
        &set_up(),
        &list(&[star("star"), star("asterisk")]),
        "[*][\\*]",
    );
}

#[track_caller]
fn assert_round_trips(path: &str, key: &str, value: &str) {
    let accessor = set_up();
    let mut data = Value::Array(PhpArray::new());
    accessor.set_value(&mut data, p(path), s(value)).unwrap();

    assert!(array(&[(key, s(value))]).identical(&data), "{data:?}");
    assert_value(&s(value), &accessor, &data, path);
    assert!(accessor.is_writable(&data, p(path)).unwrap());
}

#[test]
fn testAnEscapedWildcardRoundTrips() {
    assert_round_trips("[\\*]", "*", "star");
}

#[test]
fn testAnEscapedBackslashBeforeAWildcardRoundTrips() {
    assert_round_trips("[\\\\*]", "\\*", "backslash-star");
}

#[test]
fn testSetValueThroughAWildcardThrows() {
    assert_eq!(
        "Cannot write to the property path \"[*][name]\" because it contains a wildcard.",
        assert_error(
            set_up().set_value(&mut people(), p("[*][name]"), s("Ada")),
            &Class::InvalidArgument
        )
    );
}

#[test]
fn testIsWritableThroughAWildcard() {
    assert!(!set_up().is_writable(&people(), p("[*][name]")).unwrap());
}

#[test]
fn testIsReadableThroughAWildcard() {
    assert!(set_up().is_readable(&people(), p("[*][name]")).unwrap());
    let people = non_traversable_array_object().value(&[people()]);
    assert!(!set_up().is_readable(&people, p("[*][name]")).unwrap());
}

fn ada_and_null() -> Value {
    list(&[crate::fixtures::object(&[("name", s("Ada"))]), Value::Null])
}

#[test]
fn testGetValueThroughANullElementUnderANullSafeWildcard() {
    let people = ada_and_null();
    let names = list(&[s("Ada"), Value::Null]);

    assert_value(&names, &set_up(), &people, "[*?].name");
    assert!(set_up().is_readable(&people, p("[*?].name")).unwrap());
    assert_value(&list(&[names]), &set_up(), &list(&[people]), "[*][*?].name");
}

#[test]
fn testGetValueThroughANullElementUnderTheWildcardThrows() {
    assert_error(
        set_up().get_value(&ada_and_null(), p("[*].name")),
        &Class::UnexpectedType,
    );
}
