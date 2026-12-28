//! Port of Symfony\Component\VarExporter\Tests\DeepCloneTest.php.
//!
//! The fixture classes are [`UserClass`]es; PHP's `new \stdClass()`,
//! dates, `ArrayObject`, `ArrayIterator`, `SplObjectStorage`, `\Error` and
//! `\Exception` are php-value's, php-date's and this crate's
//! ([`Throwable`]) objects. `testSerializeProducesPureArray` checks its
//! payloads without the hard reference and the named closures (n/a, like
//! the tests on them).
//!
//! Upstream: symfony/var-exporter Tests/DeepCloneTest.php

use std::sync::{Arc, LazyLock, Once};

use php2rs_compatibility_tools::date::object::DateTime;
use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::{
    ArrayIterator, ArrayObject, EnumCase, GenericObject, StdClass,
};
use php2rs_compatibility_tools::value::serialize::{Classes, Unserializer, serialize};
use php2rs_compatibility_tools::value::spl::SplObjectStorage;
use php2rs_compatibility_tools::value::value::{Object, new_object, same_object};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value, php_array};
use php2rs_rustfony_var_exporter::throwable::Throwable;
use php2rs_rustfony_var_exporter::{DeepCloner, Exception};
use rstest::rstest;

use crate::user_class::{UserClass, UserObject, Visibility};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const FIXTURES: &str = "Symfony\\Component\\VarExporter\\Tests\\Fixtures\\";
const TESTS: &str = "Symfony\\Component\\VarExporter\\Tests\\";

pub(crate) fn fixture(name: &str) -> String {
    format!("{FIXTURES}{name}")
}

pub(crate) fn tests(name: &str) -> String {
    format!("{TESTS}{name}")
}

/// `Tests/Fixtures/MyWakeup.php`.
pub(crate) static MY_WAKEUP: LazyLock<Arc<UserClass>> = LazyLock::new(|| {
    let mut class = UserClass::new(&fixture("MyWakeup"))
        .public("sub", Value::Null)
        .public("bis", Value::Null)
        .public("baz", Value::Null)
        .public("def", Value::Int(234));
    class.sleep = Some(Arc::new(|_| vec!["sub".to_owned(), "baz".to_owned()]));
    class.wakeup = Some(Arc::new(|object: &UserObject| {
        if object
            .get("sub")
            .is_some_and(|v| v.identical(&Value::Int(123)))
        {
            object.set("bis", Value::Int(123));
            object.set("baz", Value::Int(123));
        }
    }));
    Arc::new(class)
});

/// `Tests/Fixtures/GoodNight.php`.
pub(crate) static GOOD_NIGHT: LazyLock<Arc<UserClass>> = LazyLock::new(|| {
    let name = fixture("GoodNight");
    let mut class = UserClass::new(&name)
        .public("good", Value::Null)
        .property("foo", Visibility::Protected, false, Some(Value::Null))
        .property("bar", Visibility::Private, false, Some(Value::Null));
    class.sleep = Some(Arc::new(move |object: &UserObject| {
        object.set("good", Value::from("night"));
        vec![
            "good".to_owned(),
            "\0*\0foo".to_owned(),
            format!("\0{name}\0bar"),
        ]
    }));
    Arc::new(class)
});

/// `Tests/Fixtures/FooReadonly.php`.
pub(crate) static FOO_READONLY: LazyLock<Arc<UserClass>> = LazyLock::new(|| {
    Arc::new(
        UserClass::new(&fixture("FooReadonly"))
            .public_readonly("name")
            .public_readonly("value"),
    )
});

/// `class DeepCloneDateTimeContainer`.
static DATE_TIME_CONTAINER: LazyLock<Arc<UserClass>> = LazyLock::new(|| {
    Arc::new(
        UserClass::new(&tests("DeepCloneDateTimeContainer"))
            .public_readonly("name")
            .public_readonly("storedAt"),
    )
});

/// `class DeepCloneReadonlyReference`.
static READONLY_REFERENCE: LazyLock<Arc<UserClass>> = LazyLock::new(|| {
    Arc::new(
        UserClass::new(&tests("DeepCloneReadonlyReference"))
            .public_readonly("class")
            .public_readonly("data"),
    )
});

/// `class DeepCloneWithMixedSerializationClasses`.
static MIXED: LazyLock<Arc<UserClass>> = LazyLock::new(|| {
    Arc::new(
        UserClass::new(&tests("DeepCloneWithMixedSerializationClasses"))
            .public_readonly("record")
            .public_readonly("storedAt"),
    )
});

/// `class DeepCloneSimpleRecord`.
static SIMPLE_RECORD: LazyLock<Arc<UserClass>> = LazyLock::new(|| {
    Arc::new(UserClass::new(&tests("DeepCloneSimpleRecord")).public_readonly("value"))
});

/// The anonymous class of `testSerializeUnserialize`.
static SERIALIZE_UNSERIALIZE: LazyLock<Arc<UserClass>> = LazyLock::new(|| {
    let mut class = UserClass::new("class@anonymous")
        .property("name", Visibility::Public, false, Some(Value::from("")))
        .property(
            "data",
            Visibility::Public,
            false,
            Some(Value::Array(PhpArray::new())),
        );
    class.serialize = Some(Arc::new(|object: &UserObject| {
        let mut data = PhpArray::new();
        data.insert("name", object.get("name").unwrap_or_default());
        data.insert("data", object.get("data").unwrap_or_default());
        data
    }));
    class.unserialize = Some(Arc::new(|object: &UserObject, data: &PhpArray| {
        object.set(
            "name",
            data.get(&Key::from("name")).cloned().unwrap_or_default(),
        );
        object.set(
            "data",
            data.get(&Key::from("data")).cloned().unwrap_or_default(),
        );
    }));
    Arc::new(class)
});

fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        for class in [
            &*MY_WAKEUP,
            &*GOOD_NIGHT,
            &*FOO_READONLY,
            &*DATE_TIME_CONTAINER,
            &*READONLY_REFERENCE,
            &*MIXED,
            &*SIMPLE_RECORD,
            &*SERIALIZE_UNSERIALIZE,
        ] {
            class.register();
        }
    });
}

/// `new $class()` with these properties set, as the constructor sets them.
fn new(class: &Arc<UserClass>, properties: &[(&str, Value)]) -> Value {
    register();
    let object = class.instantiate();
    for (name, value) in properties {
        object.set(name, value.clone());
    }
    Value::Object(new_object(object))
}

fn std(properties: PhpArray) -> Value {
    StdClass::object(properties)
}

fn object(value: &Value) -> Result<&Object, String> {
    value
        .as_object()
        .ok_or_else(|| format!("not an object: {}", value.debug_type()))
}

/// `$value->$name`.
fn get(value: &Value, name: &str) -> Value {
    value
        .as_object()
        .and_then(|o| {
            o.downcast_ref::<UserObject>()
                .map_or_else(|| o.property(name.as_bytes()), |u| u.get(name))
        })
        .unwrap_or_default()
}

/// `$value->$name = $new`.
fn set(value: &Value, name: &str, new: Value) {
    if let Some(o) = value.as_object() {
        if let Some(user) = o.downcast_ref::<UserObject>() {
            user.set(name, new);
        } else if let Some(store) = o.property_store() {
            store.set(name, new);
        }
    }
}

fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => same_object(a, b),
        _ => a.identical(b),
    }
}

fn deep_clone(value: &Value) -> Result<Value, Exception> {
    register();
    DeepCloner::deep_clone(value, None, false)
}

fn cloner(value: &Value) -> Result<DeepCloner, Exception> {
    register();
    DeepCloner::new(value, None, false)
}

fn foo_unit_enum() -> Value {
    Value::Object(new_object(EnumCase::new(
        fixture("FooUnitEnum"),
        "Bar",
        None,
    )))
}

fn utc_date(text: &str) -> Result<DateTimeImmutable, Box<dyn std::error::Error>> {
    Ok(DateTimeImmutable::new(
        text,
        Some(&DateTimeZone::new("UTC")?),
    )?)
}

#[test]
fn testScalars() -> TestResult {
    assert!(deep_clone(&Value::Int(42))?.identical(&Value::Int(42)));
    assert!(deep_clone(&Value::from("hello"))?.identical(&Value::from("hello")));
    assert!(deep_clone(&Value::Float(2.5))?.identical(&Value::Float(2.5)));
    assert!(deep_clone(&Value::Bool(true))?.identical(&Value::Bool(true)));
    assert!(deep_clone(&Value::Null)?.identical(&Value::Null));
    Ok(())
}

#[test]
fn testSimpleArray() -> TestResult {
    let arr = Value::Array(php_array!["a", "b", php_array![1, 2, 3]]);
    assert!(deep_clone(&arr)?.identical(&arr));
    Ok(())
}

#[test]
fn testUnitEnum() -> TestResult {
    let value = foo_unit_enum();
    assert!(deep_clone(&value)?.identical(&value));
    Ok(())
}

#[test]
fn testSimpleObject() -> TestResult {
    let obj = std(php_array!["foo" => "bar", "baz" => 123]);
    let clone = deep_clone(&obj)?;
    assert!(!same(&obj, &clone));
    assert!(loose_equals(&obj, &clone));
    assert!(get(&clone, "foo").identical(&Value::from("bar")));
    assert!(get(&clone, "baz").identical(&Value::Int(123)));
    Ok(())
}

#[test]
fn testNestedObjects() -> TestResult {
    let inner = std(php_array!["value" => "inner"]);
    let outer = std(php_array!["child" => inner.clone(), "name" => "outer"]);
    let clone = deep_clone(&outer)?;

    assert!(!same(&outer, &clone));
    assert!(!same(&inner, &get(&clone, "child")));
    assert!(get(&get(&clone, "child"), "value").identical(&Value::from("inner")));
    assert!(get(&clone, "name").identical(&Value::from("outer")));

    // Mutating original doesn't affect clone
    set(&inner, "value", Value::from("changed"));
    assert!(get(&get(&clone, "child"), "value").identical(&Value::from("inner")));
    Ok(())
}

#[test]
fn testCircularReference() -> TestResult {
    let a = std(PhpArray::new());
    let b = std(PhpArray::new());
    set(&a, "ref", b.clone());
    set(&b, "ref", a.clone());

    let clone = deep_clone(&a)?;

    assert!(!same(&a, &clone));
    assert!(!same(&b, &get(&clone, "ref")));
    assert!(same(&clone, &get(&get(&clone, "ref"), "ref")));
    Ok(())
}

#[test]
fn testArrayWithObjects() -> TestResult {
    let obj = std(php_array!["x" => 42]);
    let arr = Value::Array(php_array!["key" => obj.clone(), "str" => "hello"]);
    let clone = deep_clone(&arr)?;
    let Value::Array(clone) = clone else {
        return Err("not an array".into());
    };
    let key = clone.get(&Key::from("key")).cloned().unwrap_or_default();

    assert!(!same(&obj, &key));
    assert!(get(&key, "x").identical(&Value::Int(42)));
    assert!(
        clone
            .get(&Key::from("str"))
            .is_some_and(|v| v.identical(&Value::from("hello")))
    );

    // Mutating original doesn't affect clone
    set(&obj, "x", Value::Int(99));
    assert!(get(&key, "x").identical(&Value::Int(42)));
    Ok(())
}

#[test]
fn testSameObjectMultipleReferences() -> TestResult {
    let shared = std(php_array!["val" => "shared"]);
    let root = std(php_array!["a" => shared.clone(), "b" => shared.clone()]);
    let clone = deep_clone(&root)?;

    assert!(!same(&shared, &get(&clone, "a")));
    assert!(same(&get(&clone, "a"), &get(&clone, "b")));
    Ok(())
}

#[test]
fn testSleepWakeup() -> TestResult {
    let obj = new(
        &MY_WAKEUP,
        &[
            ("sub", Value::Int(123)),
            ("bis", Value::from("ignored_by_sleep")),
            ("baz", Value::from("baz_value")),
            ("def", Value::Int(456)),
        ],
    );
    let clone = deep_clone(&obj)?;

    assert!(!same(&obj, &clone));
    // __sleep returns ['sub', 'baz'], so 'bis' and 'def' should be reset
    assert!(get(&clone, "sub").identical(&Value::Int(123)));
    // __wakeup sets bis=123 and baz=123 when sub===123
    assert!(get(&clone, "bis").identical(&Value::Int(123)));
    assert!(get(&clone, "baz").identical(&Value::Int(123)));
    // def is not in __sleep, so it gets its default value 234
    assert!(get(&clone, "def").identical(&Value::Int(234)));
    Ok(())
}

#[test]
fn testSerializeUnserialize() -> TestResult {
    let obj = new(
        &SERIALIZE_UNSERIALIZE,
        &[
            ("name", Value::from("test")),
            ("data", Value::Array(php_array!["a", "b", "c"])),
        ],
    );
    let clone = deep_clone(&obj)?;

    assert!(!same(&obj, &clone));
    assert!(get(&clone, "name").identical(&Value::from("test")));
    assert!(get(&clone, "data").identical(&Value::Array(php_array!["a", "b", "c"])));
    Ok(())
}

#[test]
fn testReadonlyProperties() -> TestResult {
    let obj = new(
        &FOO_READONLY,
        &[
            ("name", Value::from("hello")),
            ("value", Value::from("world")),
        ],
    );
    let clone = deep_clone(&obj)?;

    assert!(!same(&obj, &clone));
    assert!(get(&clone, "name").identical(&Value::from("hello")));
    assert!(get(&clone, "value").identical(&Value::from("world")));
    Ok(())
}

#[test]
fn testReadonlyPropertyContainingReferences() -> TestResult {
    let child = std(php_array!["value" => "inner"]);
    let obj = new(
        &READONLY_REFERENCE,
        &[
            (
                "class",
                Value::from(tests("DeepCloneReadonlyReference").as_str()),
            ),
            ("data", Value::Array(php_array!["child" => child.clone()])),
        ],
    );
    let clone = deep_clone(&obj)?;

    assert!(!same(&obj, &clone));
    assert!(get(&obj, "class").identical(&get(&clone, "class")));
    let Value::Array(data) = get(&clone, "data") else {
        return Err("data is not an array".into());
    };
    let cloned_child = data.get(&Key::from("child")).cloned().unwrap_or_default();
    assert!(!same(&child, &cloned_child));
    assert!(get(&cloned_child, "value").identical(&Value::from("inner")));
    Ok(())
}

#[test]
fn testPrivateAndProtectedProperties() -> TestResult {
    register();
    // __construct: unset($this->good), $this->foo='afternoon', $this->bar='morning'
    let object = GOOD_NIGHT.instantiate();
    object.unset("good");
    object.set("foo", Value::from("afternoon"));
    object.set("bar", Value::from("morning"));
    let obj = Value::Object(new_object(object));

    let clone = deep_clone(&obj)?;

    assert!(!same(&obj, &clone));
    assert!(loose_equals(&obj, &clone));
    Ok(())
}

#[test]
fn testDateTime() -> TestResult {
    let dt = Value::Object(new_object(DateTime::new(utc_date("2024-01-15 10:30:00")?)));
    let clone = deep_clone(&dt)?;

    assert!(!same(&dt, &clone));
    assert!(loose_equals(&dt, &clone));

    // Mutating original doesn't affect clone
    object(&dt)?
        .downcast_ref::<DateTime>()
        .ok_or("not a DateTime")?
        .modify("+1 day")?;
    assert!(!loose_equals(&dt, &clone));
    Ok(())
}

#[test]
fn testDateTimeImmutable() -> TestResult {
    let dt = Value::Object(new_object(utc_date("2024-01-15 10:30:00")?));
    let clone = deep_clone(&dt)?;

    assert!(!same(&dt, &clone));
    assert!(loose_equals(&dt, &clone));
    Ok(())
}

#[test]
fn testObjectContainingDateTimeImmutable() -> TestResult {
    let stored_at = Value::Object(new_object(utc_date("2024-01-15 10:30:00")?));
    let obj = new(
        &DATE_TIME_CONTAINER,
        &[
            ("name", Value::from("test-item")),
            ("storedAt", stored_at.clone()),
        ],
    );
    let clone = deep_clone(&obj)?;

    assert!(!same(&obj, &clone));
    assert!(get(&clone, "name").identical(&Value::from("test-item")));
    assert!(!same(&stored_at, &get(&clone, "storedAt")));
    assert!(loose_equals(&stored_at, &get(&clone, "storedAt")));
    Ok(())
}

fn storage(value: &Value) -> Result<&SplObjectStorage, String> {
    object(value)?
        .downcast_ref::<SplObjectStorage>()
        .ok_or_else(|| "not a SplObjectStorage".to_owned())
}

#[test]
fn testSplObjectStorage() -> TestResult {
    let s = SplObjectStorage::new();
    let o1 = std(php_array!["id" => 1]);
    let o2 = std(php_array!["id" => 2]);
    s.attach(object(&o1)?.clone(), Value::from("info1"));
    s.attach(object(&o2)?.clone(), Value::from("info2"));
    let s = Value::Object(new_object(s));

    let clone = deep_clone(&s)?;

    assert!(!same(&s, &clone));
    assert_eq!(2, storage(&clone)?.entries().len());
    Ok(())
}

#[test]
fn testSplObjectStoragePreservesIdentityWithSharedKey() -> TestResult {
    // Same object referenced both as a key inside the storage AND outside it.
    // After deep clone, both references must point to the SAME cloned instance.
    let key = std(php_array!["id" => "shared"]);
    let storage_object = SplObjectStorage::new();
    storage_object.attach(object(&key)?.clone(), Value::from("value"));
    let graph = std(php_array![
        "storage" => Value::Object(new_object(storage_object)),
        "keyOutside" => key,
    ]);

    let clone = deep_clone(&graph)?;

    assert!(!same(
        &get(&graph, "keyOutside"),
        &get(&clone, "keyOutside")
    ));
    let entries = storage(&get(&clone, "storage"))?.entries();
    assert_eq!(1, entries.len());
    let cloned_key = entries
        .last()
        .map_or_default(|(k, _)| Value::Object(k.clone()));
    assert!(
        same(&get(&clone, "keyOutside"), &cloned_key),
        "Identity must be preserved between the storage key and the outside reference"
    );
    Ok(())
}

#[test]
fn testSplObjectStoragePreservesIdentityWithSharedValue() -> TestResult {
    // Same object referenced both as a stored value AND outside the storage.
    let value = std(php_array!["id" => "shared-value"]);
    let key = std(PhpArray::new());
    let storage_object = SplObjectStorage::new();
    storage_object.attach(object(&key)?.clone(), value.clone());
    let graph = std(php_array![
        "storage" => Value::Object(new_object(storage_object)),
        "valueOutside" => value,
    ]);

    let clone = deep_clone(&graph)?;

    let entries = storage(&get(&clone, "storage"))?.entries();
    let stored = entries.last().map_or_default(|(_, v)| v.clone());
    assert!(
        same(&get(&clone, "valueOutside"), &stored),
        "Identity must be preserved between the stored value and the outside reference"
    );
    Ok(())
}

/// `$value[$offset]`.
fn offset(value: &Value, offset: &str) -> Result<Value, Box<dyn std::error::Error>> {
    Ok(object(value)?
        .offset_get(&Value::from(offset))
        .ok_or("not ArrayAccess")??)
}

#[test]
fn testArrayObjectPreservesIdentityWithSharedItem() -> TestResult {
    let shared = std(php_array!["id" => "shared"]);
    let ao = Value::Object(new_object(ArrayObject::new(
        php_array!["inside" => shared.clone()],
    )));
    let graph = std(php_array!["ao" => ao, "outside" => shared]);

    let clone = deep_clone(&graph)?;

    assert!(
        same(
            &get(&clone, "outside"),
            &offset(&get(&clone, "ao"), "inside")?
        ),
        "Identity must be preserved between an ArrayObject item and an outside reference"
    );
    Ok(())
}

#[test]
fn testArrayIteratorPreservesIdentityWithSharedItem() -> TestResult {
    let shared = std(php_array!["id" => "shared"]);
    let ai = Value::Object(new_object(ArrayIterator::new(
        php_array!["inside" => shared.clone()],
    )));
    let graph = std(php_array!["ai" => ai, "outside" => shared]);

    let clone = deep_clone(&graph)?;

    assert!(
        same(
            &get(&clone, "outside"),
            &offset(&get(&clone, "ai"), "inside")?
        ),
        "Identity must be preserved between an ArrayIterator item and an outside reference"
    );
    Ok(())
}

#[test]
fn testFromArrayThrowsClassNotFoundException() {
    let payload = php_array![
        "classes" => "NonExistentClassXyz",
        "objectMeta" => 1,
        "prepared" => 0,
        "properties" => php_array!["NonExistentClassXyz" => php_array!["foo" => php_array!["bar"]]],
    ];
    let error = DeepCloner::from_array(payload)
        .clone_value(None, false)
        .err();
    assert!(
        matches!(&error, Some(Exception::ClassNotFound(_))),
        "{error:?}"
    );
    assert!(error.is_some_and(|e| {
        e.message()
            .contains("Class \"NonExistentClassXyz\" not found")
    }));
}

#[rstest]
#[case::missing_classes(php_array!["objectMeta" => 0, "prepared" => 0], "missing required \"classes\" key")]
#[case::missing_objectMeta(php_array!["classes" => "stdClass", "prepared" => 0], "missing required \"objectMeta\" key")]
#[case::missing_prepared(php_array!["classes" => "stdClass", "objectMeta" => 0], "missing required \"prepared\" key")]
#[case::classes_wrong_type(php_array!["classes" => Value::Null, "objectMeta" => 0, "prepared" => 0], "\"classes\" must be of type string|array, null given")]
#[case::objectMeta_wrong_type(php_array!["classes" => "stdClass", "objectMeta" => "foo", "prepared" => 0], "\"objectMeta\" must be of type int|array, string given")]
#[case::objectMeta_count_negative(php_array!["classes" => "stdClass", "objectMeta" => -1, "prepared" => 0], "\"objectMeta\" count must be non-negative")]
#[case::objectMeta_references_empty_classes(php_array!["classes" => "", "objectMeta" => 1, "prepared" => 0], "references class index 0 but \"classes\" is empty")]
#[case::cidx_out_of_range(php_array!["classes" => "stdClass", "objectMeta" => php_array![php_array![5, 0]], "prepared" => 0], "out-of-range class index 5")]
#[case::meta_wrong_shape(php_array!["classes" => "stdClass", "objectMeta" => php_array![php_array!["x", "y"]], "prepared" => 0], "must be [int, int]")]
#[case::meta_wrong_scalar(php_array!["classes" => "stdClass", "objectMeta" => php_array!["foo"], "prepared" => 0], "must be of type int|array, string given")]
#[case::states_wrong_type(php_array!["classes" => "stdClass", "objectMeta" => 0, "prepared" => 0, "states" => "foo"], "\"states\" must be of type array, string given")]
fn testFromArrayRejectsMalformedPayload(
    #[case] payload: PhpArray,
    #[case] expected_message_fragment: &str,
) {
    match DeepCloner::from_array(payload).clone_value(None, false) {
        Err(Exception::Value(message)) => {
            assert!(message.contains(expected_message_fragment), "{message}");
        }
        other => panic!("Expected ValueError, got {other:?}"),
    }
}

/// An object of a PHP class that is neither described nor registered.
fn unknown(class: &str) -> Value {
    Value::Object(new_object(GenericObject::new(class, PhpArray::new())))
}

#[rstest]
#[case::ReflectionClass(unknown("ReflectionClass"))]
#[case::ReflectionMethod(unknown("ReflectionMethod"))]
#[case::ReflectionProperty(unknown("ReflectionProperty"))]
#[case::IteratorIterator(unknown("IteratorIterator"))]
#[case::RecursiveIteratorIterator(unknown("RecursiveIteratorIterator"))]
#[case::anonymous_class(unknown("class@anonymous\0/in/Tests/DeepCloneTest.php:313$0"))]
fn testDeepCloneRejectsNonInstantiableClass(#[case] value: Value) {
    let error = deep_clone(&value).err();
    assert!(
        matches!(error, Some(Exception::NotInstantiableType(_))),
        "{error:?}"
    );
}

/// `unserialize($data)` of a value of `stdClass` and `DeepCloner` objects.
fn unserialize(data: &[u8]) -> Result<Value, Box<dyn std::error::Error>> {
    let mut classes = Classes::new();
    classes.allow("stdClass");
    classes.allow_with(
        DeepCloner::CLASS,
        Arc::new(|payload| new_object(DeepCloner::from_array(payload))),
    );
    let constants = Registry::default();
    Ok(Unserializer::new(&classes, &constants)
        .unserialize(data)?
        .ok_or("unserialize() returned false")?)
}

fn cloner_of(value: &Value) -> Result<&DeepCloner, String> {
    object(value)?
        .downcast_ref::<DeepCloner>()
        .ok_or_else(|| "not a DeepCloner".to_owned())
}

#[test]
fn testDeepCloneMatchesSerializeUnserialize() -> TestResult {
    let inner = std(php_array!["value" => "x".repeat(1000)]);
    let outer = std(php_array![
        "child" => inner.clone(),
        "items" => php_array!["a", "b", inner],
        "number" => 42,
    ]);

    let clone_a = unserialize(serialize(&outer).as_bytes())?;
    let clone_b = deep_clone(&outer)?;

    assert!(loose_equals(&clone_a, &clone_b));
    Ok(())
}

#[test]
fn testRepeatedClones() -> TestResult {
    let obj = std(php_array!["value" => "original"]);
    let deep_cloner = cloner(&obj)?;

    let first = deep_cloner.clone_value(None, false)?;
    let second = deep_cloner.clone_value(None, false)?;

    assert!(!same(&obj, &first));
    assert!(!same(&obj, &second));
    assert!(!same(&first, &second));
    assert!(loose_equals(&obj, &first));
    assert!(loose_equals(&obj, &second));

    set(&first, "value", Value::from("changed"));
    assert!(get(&second, "value").identical(&Value::from("original")));
    assert!(get(&obj, "value").identical(&Value::from("original")));
    Ok(())
}

#[test]
fn testRepeatedClonesWithNestedGraph() -> TestResult {
    let a = std(PhpArray::new());
    let b = std(PhpArray::new());
    set(&a, "ref", b.clone());
    set(&b, "ref", a.clone());
    set(&a, "data", Value::from("x".repeat(1000)));

    let cloner = cloner(&a)?;

    for _ in 0..3 {
        let clone = cloner.clone_value(None, false)?;
        assert!(!same(&a, &clone));
        assert!(same(&clone, &get(&get(&clone, "ref"), "ref")));
        assert!(get(&clone, "data").identical(&Value::from("x".repeat(1000))));
    }
    Ok(())
}

#[test]
fn testStaticValues() -> TestResult {
    let cloner = cloner(&Value::Int(42))?;
    assert!(cloner.clone_value(None, false)?.identical(&Value::Int(42)));

    let list = Value::Array(php_array!["a", "b"]);
    let cloner = DeepCloner::new(&list, None, false)?;
    assert!(cloner.clone_value(None, false)?.identical(&list));
    Ok(())
}

#[test]
fn testCloneAs() -> TestResult {
    let obj = new(
        &FOO_READONLY,
        &[
            ("name", Value::from("hello")),
            ("value", Value::from("world")),
        ],
    );
    let cloner = cloner(&obj)?;
    let clone = cloner.clone_as(&fixture("FooReadonly"), None, false)?;

    assert_eq!(fixture("FooReadonly"), object(&clone)?.class());
    assert!(!same(&obj, &clone));
    assert!(get(&clone, "name").identical(&Value::from("hello")));
    assert!(get(&clone, "value").identical(&Value::from("world")));
    Ok(())
}

#[test]
fn testCloneAsRequiresObject() -> TestResult {
    let cloner = cloner(&Value::Array(php_array![1, 2, std(PhpArray::new())]))?;
    let error = cloner.clone_as("stdClass", None, false).err();
    assert!(matches!(error, Some(Exception::Logic(_))), "{error:?}");
    Ok(())
}

#[test]
fn testOriginalMutationDoesNotAffectClone() -> TestResult {
    let child = std(php_array!["bar" => "inner"]);
    let obj = std(php_array!["foo" => "original", "child" => child.clone()]);

    let deep_cloner = cloner(&obj)?;

    // Mutate original after creating the cloner
    set(&obj, "foo", Value::from("mutated"));
    set(&child, "bar", Value::from("mutated-inner"));

    let clone = deep_cloner.clone_value(None, false)?;
    assert!(get(&clone, "foo").identical(&Value::from("original")));
    assert!(get(&get(&clone, "child"), "bar").identical(&Value::from("inner")));

    // Second clone should also be unaffected
    let second = deep_cloner.clone_value(None, false)?;
    assert!(get(&second, "foo").identical(&Value::from("original")));
    assert!(get(&get(&second, "child"), "bar").identical(&Value::from("inner")));
    Ok(())
}

fn array_copy(value: &Value) -> Result<Value, Box<dyn std::error::Error>> {
    Ok(object(value)?
        .call_method("getArrayCopy", &[])
        .ok_or("no getArrayCopy()")??)
}

#[test]
fn testOriginalArrayObjectMutationDoesNotAffectClone() -> TestResult {
    let list = Value::Object(new_object(ArrayObject::new(php_array![1])));
    let iterator = Value::Object(new_object(ArrayIterator::new(php_array![1])));
    let obj = std(php_array!["list" => list.clone(), "iterator" => iterator.clone()]);

    let cloner = cloner(&obj)?;

    object(&list)?
        .offset_set(None, Value::Int(2))
        .ok_or("no offsetSet()")??;
    object(&iterator)?
        .offset_set(None, Value::Int(2))
        .ok_or("no offsetSet()")??;

    let clone = cloner.clone_value(None, false)?;
    assert!(array_copy(&get(&clone, "list"))?.identical(&Value::Array(php_array![1])));
    assert!(array_copy(&get(&clone, "iterator"))?.identical(&Value::Array(php_array![1])));
    Ok(())
}

/// `serialize($cloner)`.
fn serialize_cloner(cloner: DeepCloner) -> Vec<u8> {
    serialize(&Value::Object(new_object(cloner)))
        .as_bytes()
        .to_vec()
}

#[test]
fn testSerializeClonerStaticValue() -> TestResult {
    let restored = unserialize(&serialize_cloner(cloner(&Value::Int(42))?))?;
    let restored = cloner_of(&restored)?;

    assert!(restored.is_static_value());
    assert!(
        restored
            .clone_value(None, false)?
            .identical(&Value::Int(42))
    );
    Ok(())
}

#[test]
fn testSerializeClonerWithObjects() -> TestResult {
    let obj = std(php_array!["foo" => "bar", "child" => std(php_array!["val" => "inner"])]);
    let data = serialize_cloner(cloner(&obj)?);

    // originals should not be in serialized form
    assert!(!String::from_utf8_lossy(&data).contains("originals"));

    let restored = unserialize(&data)?;
    let restored = cloner_of(&restored)?;
    assert!(!restored.is_static_value());

    let clone = restored.clone_value(None, false)?;
    assert!(get(&clone, "foo").identical(&Value::from("bar")));
    assert!(get(&get(&clone, "child"), "val").identical(&Value::from("inner")));
    assert!(!same(&clone, &restored.clone_value(None, false)?));
    Ok(())
}

#[test]
fn testSerializeClonerStripsEmptyProperties() -> TestResult {
    let obj = std(php_array!["foo" => "bar"]);
    let data = String::from_utf8_lossy(&serialize_cloner(cloner(&obj)?)).into_owned();

    // No refs, no states, no resolve for this simple case - should be absent
    assert!(!data.contains("states"));
    assert!(!data.contains("refs"));
    Ok(())
}

#[test]
fn testSerializeClonerWithCircularRef() -> TestResult {
    let a = std(PhpArray::new());
    let b = std(PhpArray::new());
    set(&a, "ref", b.clone());
    set(&b, "ref", a.clone());

    let restored = unserialize(&serialize_cloner(cloner(&a)?))?;
    let clone = cloner_of(&restored)?.clone_value(None, false)?;
    assert!(same(&clone, &get(&get(&clone, "ref"), "ref")));
    Ok(())
}

#[test]
fn testSerializeClonerWithNullByteKey() -> TestResult {
    let normal = std(php_array!["x" => 42]);
    let obj = std(php_array!["data" => php_array!["\0" => "nul-key", "normal" => normal.clone()]]);

    let restored = unserialize(&serialize_cloner(cloner(&obj)?))?;
    let clone = cloner_of(&restored)?.clone_value(None, false)?;
    let Value::Array(data) = get(&clone, "data") else {
        return Err("data is not an array".into());
    };
    assert!(
        data.get(&Key::from("\0"))
            .is_some_and(|v| v.identical(&Value::from("nul-key")))
    );
    let cloned_normal = data.get(&Key::from("normal")).cloned().unwrap_or_default();
    assert!(get(&cloned_normal, "x").identical(&Value::Int(42)));
    assert!(!same(&normal, &cloned_normal));
    Ok(())
}

#[test]
fn testIsStaticValue() -> TestResult {
    assert!(cloner(&Value::Int(42))?.is_static_value());
    assert!(cloner(&Value::from("hello"))?.is_static_value());
    assert!(cloner(&Value::Null)?.is_static_value());
    assert!(cloner(&Value::Bool(true))?.is_static_value());
    assert!(cloner(&Value::Array(php_array![1, "a", php_array![2]]))?.is_static_value());
    assert!(cloner(&Value::Array(PhpArray::new()))?.is_static_value());
    assert!(cloner(&foo_unit_enum())?.is_static_value());

    assert!(!cloner(&std(PhpArray::new()))?.is_static_value());
    assert!(!cloner(&Value::Array(php_array!["key" => std(PhpArray::new())]))?.is_static_value());
    Ok(())
}

#[test]
fn testMixedSerializationClassesInSameIteration() -> TestResult {
    let record = new(&SIMPLE_RECORD, &[("value", Value::from("test-value"))]);
    let stored_at = Value::Object(new_object(utc_date("2024-01-15 10:30:00")?));
    let obj = new(
        &MIXED,
        &[("record", record), ("storedAt", stored_at.clone())],
    );

    let clone = deep_clone(&obj)?;

    assert!(!same(&obj, &clone));
    assert!(get(&get(&clone, "record"), "value").identical(&Value::from("test-value")));
    assert!(!same(&stored_at, &get(&clone, "storedAt")));
    assert!(loose_equals(&stored_at, &get(&clone, "storedAt")));
    Ok(())
}

/// `assertPureArray()`: no object and no resource anywhere in `data`.
fn assert_pure_array(data: &PhpArray, path: &str) {
    for (key, value) in data.iter() {
        let key = String::from_utf8_lossy(&key.bytes()).into_owned();
        let current_path = if path.is_empty() {
            key
        } else {
            format!("{path}.{key}")
        };
        match value {
            Value::Resource(_) => {
                panic!("Found resource at path \"{current_path}\" in serialized data.")
            }
            Value::Object(object) => panic!(
                "Found object of class \"{}\" at path \"{current_path}\" in serialized data.",
                object.class()
            ),
            Value::Array(array) => assert_pure_array(array, &current_path),
            _ => {}
        }
    }
}

/// `__serialize()` of the cloner of `value`.
fn magic_serialize(value: &Value) -> Result<PhpArray, Box<dyn std::error::Error>> {
    Ok(cloner(value)?.magic_serialize().ok_or("no __serialize()")?)
}

#[test]
fn testSerializeProducesPureArray() -> TestResult {
    // Simple objects
    let obj = std(php_array!["foo" => "bar", "child" => std(php_array!["val" => "inner"])]);
    assert_pure_array(&magic_serialize(&obj)?, "");

    // Circular references
    let a = std(PhpArray::new());
    let b = std(PhpArray::new());
    set(&a, "ref", b.clone());
    set(&b, "ref", a.clone());
    assert_pure_array(&magic_serialize(&a)?, "");

    // Named closures and hard references: n/a (php-value has neither)

    // Array containing objects (objects nested inside array property)
    let inner = std(php_array!["value" => "x"]);
    let obj = std(php_array!["items" => php_array!["a", inner, "b"]]);
    assert_pure_array(&magic_serialize(&obj)?, "");
    Ok(())
}

/// `new \Error('test')` whose `trace` and `line` reflection set.
fn error_with_trace() -> Result<Value, String> {
    let e = Throwable::new("Error", "test").ok_or("no Error class")?;
    e.set(
        "trace",
        Value::Array(php_array!["file" => "test.php", "line" => 123]),
    );
    e.set("line", Value::Int(234));
    Ok(Value::Object(new_object(e)))
}

fn call(value: &Value, method: &str) -> Result<Value, Box<dyn std::error::Error>> {
    Ok(object(value)?
        .call_method(method, &[])
        .ok_or("no such method")??)
}

#[test]
fn testFromArrayWithErrorScope() -> TestResult {
    // The Hydrator must accept both 'Error' and 'TypeError' as scope names
    let e = error_with_trace()?;

    let data = php_array![
        "classes" => "Error",
        "objectMeta" => php_array![php_array![0, 1]],
        "prepared" => 0,
        "properties" => php_array![
            "Error" => php_array![
                "message" => php_array!["test"],
                "line" => php_array![234],
                "trace" => php_array![php_array!["file" => "test.php", "line" => 123]],
            ],
        ],
        "states" => php_array![1 => 0],
    ];
    let clone = DeepCloner::from_array(data).clone_value(None, false)?;
    assert_eq!("Error", object(&clone)?.class());
    assert!(call(&clone, "getMessage")?.identical(&Value::from("test")));
    assert!(call(&clone, "getLine")?.identical(&Value::Int(234)));
    assert!(call(&clone, "getTrace")?.identical(&Value::Array(
        php_array!["file" => "test.php", "line" => 123]
    )));

    let data2 = cloner(&e)?.to_array();
    let clone2 = DeepCloner::from_array(data2).clone_value(None, false)?;
    assert!(call(&clone2, "getMessage")?.identical(&Value::from("test")));
    assert!(call(&clone2, "getTrace")?.identical(&Value::Array(
        php_array!["file" => "test.php", "line" => 123]
    )));
    Ok(())
}

#[test]
fn testFromArrayWithExceptionScope() -> TestResult {
    let data = php_array![
        "classes" => "Exception",
        "objectMeta" => php_array![php_array![0, 1]],
        "prepared" => 0,
        "properties" => php_array![
            "Exception" => php_array![
                "message" => php_array!["test"],
                "trace" => php_array![PhpArray::new()],
            ],
        ],
        "states" => php_array![1 => 0],
    ];
    let clone = DeepCloner::from_array(data).clone_value(None, false)?;
    assert_eq!("Exception", object(&clone)?.class());
    assert!(call(&clone, "getMessage")?.identical(&Value::from("test")));
    Ok(())
}

#[test]
fn testToArrayFromArrayStaticValue() -> TestResult {
    let cloner = cloner(&Value::Int(42))?;
    let restored = DeepCloner::from_array(cloner.to_array());

    assert!(restored.is_static_value());
    assert!(
        restored
            .clone_value(None, false)?
            .identical(&Value::Int(42))
    );
    Ok(())
}

#[test]
fn testToArrayFromArrayWithObjects() -> TestResult {
    let obj = std(php_array!["foo" => "bar", "child" => std(php_array!["val" => "inner"])]);

    let data = cloner(&obj)?.to_array();
    assert_pure_array(&data, "");

    let restored = DeepCloner::from_array(data);
    let clone = restored.clone_value(None, false)?;

    assert!(get(&clone, "foo").identical(&Value::from("bar")));
    assert!(get(&get(&clone, "child"), "val").identical(&Value::from("inner")));
    assert!(!same(&clone, &restored.clone_value(None, false)?));
    Ok(())
}

#[test]
fn testToArrayFromArrayWithCircularRef() -> TestResult {
    let a = std(PhpArray::new());
    let b = std(PhpArray::new());
    set(&a, "ref", b.clone());
    set(&b, "ref", a.clone());

    let data = cloner(&a)?.to_array();
    assert_pure_array(&data, "");

    let clone = DeepCloner::from_array(data).clone_value(None, false)?;
    assert!(same(&clone, &get(&get(&clone, "ref"), "ref")));
    Ok(())
}

fn assert_not_allowed(result: Result<impl std::fmt::Debug, Exception>) {
    match result {
        Err(Exception::Value(message)) => {
            assert!(message.contains("\"stdClass\" is not allowed"), "{message}");
        }
        other => panic!("Expected ValueError, got {other:?}"),
    }
}

// ── $allowedClasses tests ──

#[test]
fn testConstructorRejectsDisallowedClass() {
    assert_not_allowed(DeepCloner::new(&std(PhpArray::new()), Some(&[]), false));
}

#[test]
fn testCloneRejectsDisallowedClass() -> TestResult {
    let cloner = cloner(&std(PhpArray::new()))?;
    assert_not_allowed(cloner.clone_value(Some(&[]), false));
    Ok(())
}

#[test]
fn testClonePermitsListedClass() -> TestResult {
    let cloner = cloner(&std(PhpArray::new()))?;
    let clone = cloner.clone_value(Some(&["stdClass"]), false)?;
    assert_eq!("stdClass", object(&clone)?.class());
    Ok(())
}

#[test]
fn testDeepCloneWithAllowedClasses() -> TestResult {
    let o = std(php_array!["x" => 1]);
    let clone = DeepCloner::deep_clone(&o, Some(&["stdClass"]), false)?;
    assert!(get(&clone, "x").identical(&Value::Int(1)));
    Ok(())
}

#[test]
fn testDeepCloneRejectsDisallowedClass() {
    assert_not_allowed(DeepCloner::deep_clone(
        &std(PhpArray::new()),
        Some(&["DateTime"]),
        false,
    ));
}
