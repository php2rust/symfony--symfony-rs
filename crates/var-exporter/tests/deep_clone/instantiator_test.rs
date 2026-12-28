//! Port of Symfony\Component\VarExporter\Tests\InstantiatorTest.php.
//! `testPhpReferences` is n/a (php-value has no references).
//!
//! Upstream: symfony/var-exporter Tests/InstantiatorTest.php

use std::sync::{Arc, LazyLock, Once};

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::object::{ArrayObject, StdClass};
use php2rs_compatibility_tools::value::value::new_object;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_var_exporter::{Exception, Instantiator};
use rstest::rstest;

use crate::user_class::{UserClass, Visibility};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const NAMESPACE: &str = "Symfony\\Component\\VarExporter\\Tests";

/// `class Foo`.
static FOO: LazyLock<Arc<UserClass>> = LazyLock::new(|| {
    Arc::new(
        UserClass::new(&format!("{NAMESPACE}\\Foo"))
            .property("prot", Visibility::Protected, false, Some(Value::Null))
            .property("priv", Visibility::Private, false, Some(Value::Null))
            .property("ro", Visibility::Public, true, None),
    )
});

/// `#[\AllowDynamicProperties] class Bar extends Foo`.
static BAR: LazyLock<Arc<UserClass>> = LazyLock::new(|| {
    Arc::new(
        UserClass::new(&format!("{NAMESPACE}\\Bar"))
            .extends(&FOO)
            .property("priv", Visibility::Private, false, Some(Value::Null)),
    )
});

fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        FOO.register();
        BAR.register();
    });
}

#[test]
fn testNotFoundClass() {
    match Instantiator::instantiate("SomeNotExistingClass", &PhpArray::new(), &[]) {
        Err(Exception::ClassNotFound(message)) => {
            assert_eq!("Class \"SomeNotExistingClass\" not found.", message);
        }
        other => panic!("Expected ClassNotFoundException, got {other:?}"),
    }
}

#[rstest]
#[case::data_set_0("ReflectionClass")]
#[case::data_set_1("SplHeap")]
#[case::data_set_2("Throwable")]
#[case::data_set_3("Closure")]
#[case::data_set_4("SplFileInfo")]
fn testFailingInstantiation(#[case] class: &str) {
    match Instantiator::instantiate(class, &PhpArray::new(), &[]) {
        Err(Exception::NotInstantiableType(message)) => {
            assert!(message.ends_with("\" is not instantiable."), "{message}");
        }
        other => panic!("Expected NotInstantiableTypeException, got {other:?}"),
    }
}

/// `ksort((array) $object)`.
fn sorted_properties(
    object: &php2rs_compatibility_tools::value::value::Object,
) -> Vec<(Vec<u8>, Value)> {
    let mut properties: Vec<(Vec<u8>, Value)> = object
        .properties()
        .iter()
        .map(|(k, v)| (k.bytes().into_owned(), v.clone()))
        .collect();
    properties.sort_by(|a, b| a.0.cmp(&b.0));
    properties
}

#[test]
fn testInstantiate() -> TestResult {
    register();
    let p = php_array!["p" => 123];
    let expected = StdClass::object(p.clone());
    assert!(loose_equals(
        &expected,
        &Value::Object(Instantiator::instantiate("stdClass", &p, &[])?)
    ));
    assert!(loose_equals(
        &expected,
        &Value::Object(Instantiator::instantiate("STDcLASS", &p, &[])?)
    ));
    assert!(loose_equals(
        &Value::Object(new_object(ArrayObject::new(php_array![123]))),
        &Value::Object(Instantiator::instantiate(
            "ArrayObject",
            &php_array!["\0" => php_array![php_array![123]]],
            &[],
        )?)
    ));

    let bar_priv = format!("\0{NAMESPACE}\\Bar\0priv");
    let foo_priv = format!("\0{NAMESPACE}\\Foo\0priv");
    let expected: Vec<(Vec<u8>, Value)> = vec![
        (b"\0*\0prot".to_vec(), Value::Int(345)),
        (bar_priv.into_bytes(), Value::Int(123)),
        (foo_priv.into_bytes(), Value::Int(234)),
        (b"dyn".to_vec(), Value::Int(456)),
        (b"ro".to_vec(), Value::Int(567)),
    ];
    let same = |actual: &[(Vec<u8>, Value)]| {
        actual.len() == expected.len()
            && actual
                .iter()
                .zip(&expected)
                .all(|(a, e)| a.0 == e.0 && a.1.identical(&e.1))
    };

    let actual = Instantiator::instantiate(
        BAR.name.as_str(),
        &php_array!["dyn" => 456, "ro" => 567, "prot" => 345, "priv" => 123],
        &[(FOO.name.as_str(), php_array!["priv" => 234])],
    )?;
    assert!(same(&sorted_properties(&actual)));

    let mut mangled = PhpArray::new();
    for (key, value) in &expected {
        mangled.insert(
            php2rs_compatibility_tools::value::Key::from_bytes(key),
            value.clone(),
        );
    }
    let actual = Instantiator::instantiate(BAR.name.as_str(), &mangled, &[])?;
    assert!(same(&sorted_properties(&actual)));

    let e = Instantiator::instantiate("Exception", &php_array!["trace" => php_array![234]], &[])?;
    assert!(
        e.call_method("getTrace", &[])
            .ok_or("no getTrace()")??
            .identical(&Value::Array(php_array![234]))
    );
    Ok(())
}
