//! Tests/Argument/LazyProxyArgumentTest.php at symfony/dependency-injection
//! v8.2.2. Names and assertions are PHPUnit's; the `TestWith` rows run in a
//! loop.
//!
//! Upstream: symfony/dependency-injection Tests/Argument/LazyProxyArgumentTest.php

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::argument::LazyProxyArgument;
use php2rs_rustfony_dependency_injection::{ErrorKind, Reference};

fn none() -> Value {
    Value::from(PhpArray::new())
}

#[track_caller]
fn assert_values(
    reference: &Reference,
    interfaces: PhpArray,
    resolved: Value,
    argument: &LazyProxyArgument,
) {
    let expected = Value::from(PhpArray::list([
        Value::from(reference.clone()),
        Value::from(interfaces),
        resolved,
    ]));
    let actual = Value::from(argument.values());
    assert!(loose_equals(&expected, &actual), "{actual:?}");
}

#[test]
fn testGetValues() {
    let rows = [
        (none(), php_array![]),
        (Value::from("SomeInterface"), php_array!["SomeInterface"]),
        (
            Value::from(php_array!["SomeInterface"]),
            php_array!["SomeInterface"],
        ),
        (
            Value::from(php_array!["SomeInterface", "AnotherInterface"]),
            php_array!["SomeInterface", "AnotherInterface"],
        ),
    ];
    for (interfaces, expected) in rows {
        let reference = Reference::new("a");
        let argument = LazyProxyArgument::new(reference.clone(), &interfaces).unwrap();

        assert_values(&reference, expected, Value::Null, &argument);
    }
}

#[test]
fn testGetValuesDefaultsToNoInterface() {
    let reference = Reference::new("a");
    let argument = LazyProxyArgument::new(reference.clone(), &none()).unwrap();

    assert_values(&reference, php_array![], Value::Null, &argument);
}

#[test]
fn testSetValues() {
    let argument = LazyProxyArgument::new(Reference::new("a"), &none()).unwrap();
    let reference = Reference::new("b");
    argument
        .set_values(&PhpArray::list([
            Value::from(reference.clone()),
            Value::from("SomeInterface"),
        ]))
        .unwrap();

    assert_values(
        &reference,
        php_array!["SomeInterface"],
        Value::Null,
        &argument,
    );
}

#[test]
fn testSetValuesKeepsInterfacesWhenNotProvided() {
    let argument =
        LazyProxyArgument::new(Reference::new("a"), &Value::from("SomeInterface")).unwrap();
    let reference = Reference::new("b");
    argument
        .set_values(&PhpArray::list([Value::from(reference.clone())]))
        .unwrap();

    assert_values(
        &reference,
        php_array!["SomeInterface"],
        Value::Null,
        &argument,
    );
}

#[test]
fn testSetValuesWithResolvedReference() {
    let reference = Reference::new("a");
    let argument =
        LazyProxyArgument::new(reference.clone(), &Value::from("SomeInterface")).unwrap();
    let resolved = Value::from(Reference::new(".lazy.a"));
    argument
        .set_values(&PhpArray::list([
            Value::from(reference.clone()),
            Value::from(php_array!["SomeInterface"]),
            resolved.clone(),
        ]))
        .unwrap();

    assert_values(&reference, php_array!["SomeInterface"], resolved, &argument);
}

#[test]
fn testInvalidInterfacesThrows() {
    for interfaces in [
        Value::from(""),
        Value::from(php_array![""]),
        Value::from(php_array![Value::Null]),
        Value::from(php_array![123]),
        Value::from(php_array![true]),
        Value::from(php_array!["SomeInterface", ""]),
    ] {
        let e = LazyProxyArgument::new(Reference::new("a"), &interfaces).unwrap_err();
        assert_eq!(&ErrorKind::InvalidArgument, e.kind());
        assert_eq!(
            "A lazy proxy argument expects $interfaces to be a non-empty string or an array of non-empty strings.",
            e.message()
        );
    }
}
