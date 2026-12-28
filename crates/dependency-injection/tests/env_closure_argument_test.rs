//! Tests/Argument/EnvClosureArgumentTest.php at symfony/dependency-injection
//! 7e8d8611. Names and assertions are PHPUnit's; the serialized bytes are
//! the ones PHP 8.4 writes.
//!
//! Upstream: symfony/dependency-injection Tests/Argument/EnvClosureArgumentTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::{Classes, serialize, unserialize};
use php2rs_rustfony_dependency_injection::argument::EnvClosureArgument;
use rstest::{fixture, rstest};

#[fixture]
fn classes() -> Classes {
    let mut classes = Classes::new();
    EnvClosureArgument::allow_unserialize(&mut classes);
    classes
}

/// `unserialize(serialize($argument))`, with the serialized bytes.
fn round_trip(argument: EnvClosureArgument, classes: &Classes) -> (Vec<u8>, Value) {
    let data = serialize(&Value::from(argument)).as_bytes().to_vec();
    let value = unserialize(&data, classes, &Registry::default()).unwrap();
    (data, value)
}

#[rstest]
fn testSerializationWithoutDefault(classes: Classes) {
    let (data, value) = round_trip(
        EnvClosureArgument::new("%env(FOO)%", Value::Null, false).unwrap(),
        &classes,
    );
    assert_eq!(
        br#"O:65:"Symfony\Component\DependencyInjection\Argument\EnvClosureArgument":2:{s:5:"value";s:10:"%env(FOO)%";s:10:"stringable";b:0;}"#.as_slice(),
        data.as_slice()
    );
    let argument = EnvClosureArgument::from_value(&value).unwrap();
    assert_eq!("%env(FOO)%", argument.value());
    assert!(matches!(argument.default_value(), Value::Null));
    assert!(!argument.is_stringable());
}

#[rstest]
fn testSerializationWithDefault(classes: Classes) {
    let (data, value) = round_trip(
        EnvClosureArgument::new("%env(FOO)%", Value::from("bar"), true).unwrap(),
        &classes,
    );
    assert_eq!(
        br#"O:65:"Symfony\Component\DependencyInjection\Argument\EnvClosureArgument":3:{s:7:"default";s:3:"bar";s:5:"value";s:10:"%env(FOO)%";s:10:"stringable";b:1;}"#.as_slice(),
        data.as_slice()
    );
    let argument = EnvClosureArgument::from_value(&value).unwrap();
    assert_eq!("%env(FOO)%", argument.value());
    assert!(argument.default_value().identical(&Value::from("bar")));
    assert!(argument.is_stringable());
}
