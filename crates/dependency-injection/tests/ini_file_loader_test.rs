//! Tests/Loader/IniFileLoaderTest.php at symfony/dependency-injection
//! 7e8d8611. Names and assertions are PHPUnit's; a data provider's rows
//! run in a loop. `PHP_VERSION` is a constant the test defines for the
//! loader (`set_constants()`); the port has no PHP process to read it
//! from. Tests skip, with a note, when `upstream/` is not fetched.
//!
//! testTypeConversionsWithNativePhp compares the provider with
//! `parse_ini_string()`'s `INI_SCANNER_TYPED` mode; its rows that
//! upstream skips are left out.
//!
//! Upstream: symfony/dependency-injection Tests/Loader/IniFileLoaderTest.php

use std::sync::Arc;

use loader_support::{assert_error, di};
use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::ContainerBuilder;
use php2rs_rustfony_dependency_injection::loader::{
    IniFileLoader, ScannerMode, SharedContainer, parse_ini_string, shared,
};
use symfony_config::FileLocator;
use symfony_config::loader::LoaderInterface;

use crate::loader_support;

const PHP_VERSION: &str = "8.4.27";

fn set_up() -> Option<(SharedContainer, Arc<IniFileLoader>)> {
    let fixtures = loader_support::fixtures()?;
    let container = shared(ContainerBuilder::new());
    let loader = IniFileLoader::new(
        container.clone(),
        Arc::new(FileLocator::new([format!("{fixtures}/ini")])),
        None,
        false,
    );
    let mut constants = Registry::with_core();
    constants.define("PHP_VERSION", Value::from(PHP_VERSION));
    loader.set_constants(Arc::new(constants));
    Some((container, loader))
}

fn all(container: &SharedContainer) -> PhpArray {
    container.lock().unwrap().get_parameter_bag().all().clone()
}

#[test]
fn testIniFileCanBeLoaded() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    loader.load(&Value::from("parameters.ini"), None).unwrap();
    assert_eq!(
        php_array!["foo" => "bar", "bar" => "%foo%"],
        all(&container),
        "->load() takes a single file name as its first argument"
    );
}

/// `getTypeConversions()`: key, value, whether `INI_SCANNER_TYPED`
/// gives it.
fn get_type_conversions() -> Vec<(&'static str, Value, bool)> {
    vec![
        ("true_comment", Value::Bool(true), true),
        ("true", Value::Bool(true), true),
        ("false", Value::Bool(false), true),
        ("on", Value::Bool(true), true),
        ("off", Value::Bool(false), true),
        ("yes", Value::Bool(true), true),
        ("no", Value::Bool(false), true),
        ("none", Value::Bool(false), true),
        ("null", Value::Null, true),
        ("constant", Value::from(PHP_VERSION), true),
        ("12_int", Value::Int(12), true),
        ("12_string", Value::from("12"), true),
        ("12_quoted_number", Value::Int(12), false),
        ("12_comment", Value::Int(12), true),
        ("12_string_comment", Value::from("12"), true),
        ("12_quoted_number_comment", Value::Int(12), false),
        ("-12_negative", Value::Int(-12), true),
        ("one", Value::Int(1), true),
        ("zero", Value::Int(0), true),
        ("0b0110_byte_string", Value::Int(0b0110), false),
        (
            "11112222333344445555_great_number",
            Value::from("1111,2222,3333,4444,5555"),
            true,
        ),
        ("0777_number_starting_with_0", Value::Int(0o777), false),
        ("255_hexadecimal", Value::Int(0xff), false),
        ("100.0_exponential", Value::Float(1e2), false),
        ("-120.0_exponential", Value::Float(-1.2E2), false),
        ("-10100.1_negative_float", Value::Float(-10100.1), false),
        ("-10,100.1_negative_float", Value::from("-10,100.1"), true),
        ("list", Value::Array(php_array![1, 2]), true),
        (
            "map",
            Value::Array(php_array!["one" => 1, "two" => 2]),
            true,
        ),
    ]
}

#[test]
fn testTypeConversions() {
    for (key, value, _) in get_type_conversions() {
        let Some((container, loader)) = set_up() else {
            return;
        };
        loader.load(&Value::from("types.ini"), None).unwrap();
        let parameters = all(&container);
        assert!(
            value.identical(parameters.get(&Key::from(key)).unwrap()),
            "->load() converts values to PHP types: {key}: {:?}",
            parameters.get(&Key::from(key))
        );
    }
}

#[test]
fn testTypeConversionsWithNativePhp() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let mut constants = Registry::with_core();
    constants.define("PHP_VERSION", Value::from(PHP_VERSION));
    let content = std::fs::read(format!("{fixtures}/ini/types.ini")).unwrap();
    let expected = parse_ini_string(&content, ScannerMode::Typed, &constants).unwrap();
    let Some(Value::Array(parameters)) = expected.get(&Key::from("parameters")) else {
        panic!("no [parameters] section");
    };
    for (key, value, supported) in get_type_conversions() {
        if !supported {
            // markTestSkipped(): Converting the value "%s" to "%s" is not supported by the IniFileLoader.
            continue;
        }
        assert!(
            value.identical(parameters.get(&Key::from(key)).unwrap()),
            "->load() converts values to PHP types: {key}: {:?}",
            parameters.get(&Key::from(key))
        );
    }
}

#[test]
fn testExceptionIsRaisedWhenIniFileDoesNotExist() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = loader.load(&Value::from("foo.ini"), None).unwrap_err();
    assert_error(
        &e,
        "InvalidArgumentException",
        "The file \"foo.ini\" does not exist (in:",
    );
}

#[test]
fn testExceptionIsRaisedWhenIniFileCannotBeParsed() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = loader.load(&Value::from("nonvalid.ini"), None).unwrap_err();
    assert_error(
        &e,
        &di("InvalidArgumentException"),
        "The \"nonvalid.ini\" file is not valid.",
    );
}

#[test]
fn testExceptionIsRaisedWhenIniFileIsAlmostValid() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = loader
        .load(&Value::from("almostvalid.ini"), None)
        .unwrap_err();
    assert_error(
        &e,
        &di("InvalidArgumentException"),
        "The \"almostvalid.ini\" file is not valid.",
    );
}

#[test]
fn testSupports() {
    let loader = IniFileLoader::new(
        shared(ContainerBuilder::new()),
        Arc::new(FileLocator::default()),
        None,
        false,
    );

    assert!(
        loader.supports(&Value::from("foo.ini"), None),
        "->supports() returns true if the resource is loadable"
    );
    assert!(
        !loader.supports(&Value::from("foo.foo"), None),
        "->supports() returns false if the resource is not loadable"
    );
    assert!(
        loader.supports(&Value::from("with_wrong_ext.yml"), Some(b"ini")),
        "->supports() returns true if the resource with forced type is loadable"
    );
}

#[test]
fn testWhenEnv() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let container = shared(ContainerBuilder::new());
    let loader = IniFileLoader::new(
        container.clone(),
        Arc::new(FileLocator::new([format!("{fixtures}/ini")])),
        Some("some-env"),
        false,
    );
    loader.load(&Value::from("when-env.ini"), None).unwrap();

    assert!(
        Value::Array(php_array!["foo" => 234, "bar" => 345])
            .identical(&Value::Array(all(&container)))
    );
}
