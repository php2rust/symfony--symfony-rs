//! Port of Symfony\Component\VarExporter\Tests\HydratorTest.php.
//!
//! Upstream: symfony/var-exporter Tests/HydratorTest.php

use std::sync::{Arc, LazyLock, Once};

use php2rs_compatibility_tools::value::object::{ArrayIterator, ArrayObject, StdClass};
use php2rs_compatibility_tools::value::spl::SplObjectStorage;
use php2rs_compatibility_tools::value::value::{Object, new_object, same_object};
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_var_exporter::{Exception, Hydrator, Instantiator};

use crate::user_class::{UserClass, UserObject, Visibility};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const CLASS: &str = "Symfony\\Component\\VarExporter\\Tests\\HydratorTestClass";

/// `class HydratorTestClass`.
static HYDRATOR_TEST_CLASS: LazyLock<Arc<UserClass>> = LazyLock::new(|| {
    Arc::new(
        UserClass::new(CLASS)
            .property(
                "status",
                Visibility::Public,
                false,
                Some(Value::from("new")),
            )
            .property("value", Visibility::Private, true, None),
    )
});

fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| HYDRATOR_TEST_CLASS.register());
}

/// `new HydratorTestClass($value)`.
fn new_hydrator_test_class(value: i64) -> Object {
    register();
    let object = HYDRATOR_TEST_CLASS.instantiate();
    object.set("value", Value::Int(value));
    new_object(object)
}

fn user(object: &Object) -> Result<&UserObject, &'static str> {
    object
        .downcast_ref::<UserObject>()
        .ok_or("not a HydratorTestClass")
}

/// `getValue()`.
fn get_value(object: &Object) -> Result<Value, &'static str> {
    Ok(user(object)?.get("value").unwrap_or_default())
}

#[test]
fn testHydrateInitializedReadonlyPropertySameValueIsIdempotent() -> TestResult {
    let object = new_hydrator_test_class(123);

    Hydrator::hydrate(
        &object,
        &php_array!["value" => 123, "status" => "hydrated"],
        &[],
    )?;

    assert!(get_value(&object)?.identical(&Value::Int(123)));
    assert!(
        object
            .property(b"status")
            .is_some_and(|v| v.identical(&Value::from("hydrated")))
    );
    Ok(())
}

#[test]
fn testHydrateInitializedReadonlyPropertyDifferentValueThrows() {
    let object = new_hydrator_test_class(123);

    match Hydrator::hydrate(&object, &php_array!["value" => 456], &[]) {
        Err(Exception::Error(message)) => {
            assert!(
                message.contains("Cannot modify readonly property"),
                "{message}"
            );
        }
        other => panic!("Expected Error, got {other:?}"),
    }
}

#[test]
fn testHydrateUninitializedReadonlyProperty() -> TestResult {
    register();
    let object = Instantiator::instantiate(CLASS, &PhpArray::new(), &[])?;

    Hydrator::hydrate(&object, &php_array!["value" => 456], &[])?;

    assert!(get_value(&object)?.identical(&Value::Int(456)));
    Ok(())
}

#[test]
fn testHydrateUninitializedReadonlyPropertyAfterHydratorPrimedReflector() -> TestResult {
    Hydrator::hydrate(
        &new_hydrator_test_class(123),
        &php_array!["status" => "hydrated"],
        &[],
    )?;

    let object = Instantiator::instantiate(CLASS, &PhpArray::new(), &[])?;

    Hydrator::hydrate(&object, &php_array!["value" => 456], &[])?;

    assert!(get_value(&object)?.identical(&Value::Int(456)));
    Ok(())
}

#[test]
fn testHydrateSplObjectStorageMagicNullKey() -> TestResult {
    let key1 = new_object(StdClass::from_array(PhpArray::new()));
    let key2 = new_object(StdClass::from_array(PhpArray::new()));
    let storage = new_object(SplObjectStorage::new());

    Hydrator::hydrate(
        &storage,
        &php_array!["\0" => php_array![
            Value::Object(key1.clone()), "info1", Value::Object(key2.clone()), "info2",
        ]],
        &[],
    )?;

    let entries = storage
        .downcast_ref::<SplObjectStorage>()
        .ok_or("not a SplObjectStorage")?
        .entries();
    assert_eq!(2, entries.len());
    let info = |key: &Object| {
        entries
            .iter()
            .find(|(k, _)| same_object(k, key))
            .map(|(_, info)| info.clone())
    };
    assert!(info(&key1).is_some());
    assert!(info(&key2).is_some());
    assert!(info(&key1).is_some_and(|v| v.identical(&Value::from("info1"))));
    assert!(info(&key2).is_some_and(|v| v.identical(&Value::from("info2"))));
    Ok(())
}

fn array_copy(object: &Object) -> Result<Value, Box<dyn std::error::Error>> {
    Ok(object
        .call_method("getArrayCopy", &[])
        .ok_or("no getArrayCopy()")??)
}

#[test]
fn testHydrateArrayObjectMagicNullKey() -> TestResult {
    let array_object = new_object(ArrayObject::new(PhpArray::new()));

    Hydrator::hydrate(
        &array_object,
        &php_array!["\0" => php_array![php_array!["a" => 1, "b" => 2]]],
        &[],
    )?;

    assert!(array_copy(&array_object)?.identical(&Value::Array(php_array!["a" => 1, "b" => 2])));
    Ok(())
}

#[test]
fn testHydrateArrayIteratorMagicNullKey() -> TestResult {
    let iterator = new_object(ArrayIterator::new(PhpArray::new()));

    Hydrator::hydrate(
        &iterator,
        &php_array!["\0" => php_array![php_array!["x" => 10, "y" => 20]]],
        &[],
    )?;

    assert!(array_copy(&iterator)?.identical(&Value::Array(php_array!["x" => 10, "y" => 20])));
    Ok(())
}
