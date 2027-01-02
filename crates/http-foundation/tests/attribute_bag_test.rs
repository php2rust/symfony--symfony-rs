//! Session/Attribute/AttributeBagTest.php at symfony/http-foundation
//! v8.2.3. Names and assertions are PHPUnit's; each data set of a provider
//! is a case of the same test. `setUp()` is [`set_up`]; the array the bag
//! is initialized with is a [`Reference`].
//!
//! Upstream: symfony/http-foundation Tests/Session/Attribute/AttributeBagTest.php

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::value::same_object;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_http_foundation::php::Reference;
use php2rs_rustfony_http_foundation::session::attribute::attribute_bag::AttributeBag;
use php2rs_rustfony_http_foundation::session::attribute::attribute_bag_interface::AttributeBagInterface;
use php2rs_rustfony_http_foundation::session::session_bag_interface::SessionBagInterface;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn s(text: &str) -> Value {
    Value::string(text)
}

fn map(pairs: Vec<(&str, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(key, value);
    }
    array
}

fn array() -> PhpArray {
    map(vec![
        ("hello", s("world")),
        ("always", s("be happy")),
        ("user.login", s("drak")),
        (
            "csrf.token",
            Value::Array(map(vec![("a", s("1234")), ("b", s("4321"))])),
        ),
        (
            "category",
            Value::Array(map(vec![(
                "fishing",
                Value::Array(map(vec![("first", s("cod")), ("second", s("sole"))])),
            )])),
        ),
    ])
}

fn set_up() -> Result<AttributeBag, Box<dyn std::error::Error>> {
    let bag = AttributeBag::new("_sf");
    bag.initialize(&Reference::new(Value::Array(array())))?;
    Ok(bag)
}

fn attributes_provider() -> Vec<(&'static str, Value, bool)> {
    vec![
        ("hello", s("world"), true),
        ("always", s("be happy"), true),
        ("user.login", s("drak"), true),
        (
            "csrf.token",
            Value::Array(map(vec![("a", s("1234")), ("b", s("4321"))])),
            true,
        ),
        (
            "category",
            Value::Array(map(vec![(
                "fishing",
                Value::Array(map(vec![("first", s("cod")), ("second", s("sole"))])),
            )])),
            true,
        ),
        ("user2.login", Value::Null, false),
        ("never", Value::Null, false),
        ("bye", Value::Null, false),
        ("bye/for/now", Value::Null, false),
    ]
}

#[test]
fn testInitialize() -> TestResult {
    let bag = AttributeBag::default();
    bag.initialize(&Reference::new(Value::Array(array())))?;
    assert_eq!(array(), bag.all()?);
    let changed = map(vec![("should", s("change"))]);
    bag.initialize(&Reference::new(Value::Array(changed.clone())))?;
    assert_eq!(changed, bag.all()?);
    Ok(())
}

#[test]
fn testGetStorageKey() -> TestResult {
    let bag = set_up()?;
    assert_eq!("_sf", bag.get_storage_key());
    let attribute_bag = AttributeBag::new("test");
    assert_eq!("test", attribute_bag.get_storage_key());
    Ok(())
}

#[test]
fn testGetSetName() -> TestResult {
    let bag = set_up()?;
    assert_eq!("attributes", bag.get_name());
    bag.set_name("foo");
    assert_eq!("foo", bag.get_name());
    Ok(())
}

#[test]
fn testHas() -> TestResult {
    for (key, _value, exists) in attributes_provider() {
        assert_eq!(exists, set_up()?.has(key), "{key}");
    }
    Ok(())
}

#[test]
fn testGet() -> TestResult {
    for (key, value, _expected) in attributes_provider() {
        assert_eq!(value, set_up()?.get(key, Value::Null)?, "{key}");
    }
    Ok(())
}

#[test]
fn testGetDefaults() -> TestResult {
    let bag = set_up()?;
    assert_eq!(Value::Null, bag.get("user2.login", Value::Null)?);
    assert_eq!(s("default"), bag.get("user2.login", s("default"))?);
    Ok(())
}

#[test]
fn testSet() -> TestResult {
    for (key, value, _expected) in attributes_provider() {
        let bag = set_up()?;
        bag.set(key, value.clone())?;
        assert_eq!(value, bag.get(key, Value::Null)?, "{key}");
    }
    Ok(())
}

#[test]
fn testAll() -> TestResult {
    let bag = set_up()?;
    assert_eq!(array(), bag.all()?);

    bag.set("hello", s("fabien"))?;
    let mut expected = array();
    expected.insert("hello", s("fabien"));
    assert_eq!(expected, bag.all()?);
    Ok(())
}

#[test]
fn testReplace() -> TestResult {
    let bag = set_up()?;
    let array = map(vec![("name", s("jack")), ("foo.bar", s("beep"))]);
    bag.replace(&array)?;
    assert_eq!(array, bag.all()?);
    assert_eq!(Value::Null, bag.get("hello", Value::Null)?);
    assert_eq!(Value::Null, bag.get("always", Value::Null)?);
    assert_eq!(Value::Null, bag.get("user.login", Value::Null)?);
    Ok(())
}

#[test]
fn testRemove() -> TestResult {
    let bag = set_up()?;
    assert_eq!(s("world"), bag.get("hello", Value::Null)?);
    bag.remove("hello");
    assert_eq!(Value::Null, bag.get("hello", Value::Null)?);

    assert_eq!(s("be happy"), bag.get("always", Value::Null)?);
    bag.remove("always");
    assert_eq!(Value::Null, bag.get("always", Value::Null)?);

    assert_eq!(s("drak"), bag.get("user.login", Value::Null)?);
    bag.remove("user.login");
    assert_eq!(Value::Null, bag.get("user.login", Value::Null)?);
    Ok(())
}

#[test]
fn testClear() -> TestResult {
    let bag = set_up()?;
    bag.clear()?;
    assert_eq!(PhpArray::new(), bag.all()?);
    Ok(())
}

#[test]
fn testGetIterator() -> TestResult {
    let bag = set_up()?;
    let array = array();
    let mut i = 0;
    for (key, val) in bag.get_iterator()? {
        assert_eq!(array.get(&Key::from_bytes(key.as_bytes())), Some(&val));
        i += 1;
    }
    assert_eq!(array.len(), i);
    Ok(())
}

#[test]
fn testCount() -> TestResult {
    assert_eq!(array().len(), set_up()?.count());
    Ok(())
}

/// `$value->foo = $text`.
#[expect(clippy::expect_used, reason = "the tests give a stdClass")]
fn set_foo(value: &Value, text: &str) {
    value
        .as_object()
        .and_then(|object| object.property_store())
        .expect("a stdClass")
        .set("foo", s(text));
}

fn foo(value: &Value) -> Option<Value> {
    value.as_object().and_then(|object| object.property(b"foo"))
}

/// `$expected === $actual`, where the objects are the same instances.
fn same(expected: &Value, actual: &Value) -> bool {
    match (expected, actual) {
        (Value::Object(a), Value::Object(b)) => same_object(a, b),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len()
                && a.iter()
                    .zip(b.iter())
                    .all(|((k1, v1), (k2, v2))| k1 == k2 && same(v1, v2))
        }
        (Value::Object(_) | Value::Array(_), _) | (_, Value::Object(_) | Value::Array(_)) => false,
        _ => expected == actual,
    }
}

/// `$array[$key]`.
fn entry(array: &Value, key: impl Into<Key>) -> Value {
    match array {
        Value::Array(array) => array.get(&key.into()).cloned().unwrap_or_default(),
        _ => Value::Null,
    }
}

/// `new AttributeBag('_sf2_attributes', true)`, initialized with `$array`.
fn isolated(array: &Reference) -> Result<AttributeBag, Box<dyn std::error::Error>> {
    let bag = AttributeBag::new("_sf2_attributes").with_options(true, false);
    bag.initialize(array)?;
    Ok(bag)
}

#[test]
fn testNumericKeysAreExposedAsStrings() -> TestResult {
    let bag = AttributeBag::default();
    bag.set("123", s("foo"))?;
    bag.set("bar", s("baz"))?;

    let keys: Vec<PhpString> = bag
        .get_iterator()?
        .into_iter()
        .map(|(key, _)| key)
        .collect();
    assert_eq!(keys, [PhpString::from("123"), PhpString::from("bar")]);
    Ok(())
}

#[test]
fn testGetDoesNotIsolateValuesByDefault() -> TestResult {
    let object = StdClass::object(PhpArray::new());
    let bag = AttributeBag::default();
    bag.initialize(&Reference::new(Value::Array(
        php_array!["obj" => object.clone()],
    )))?;

    assert!(same(&object, &bag.get("obj", Value::Null)?));
    Ok(())
}

#[test]
fn testIsolatedGetReturnsTheSameCopyEveryTime() -> TestResult {
    let object = StdClass::object(php_array!["foo" => "bar"]);
    let scalars = Value::Array(php_array!["a" => 1]);
    let array = Reference::new(Value::Array(map(vec![
        ("obj", object.clone()),
        ("list", Value::Array(PhpArray::list([object.clone()]))),
        ("scalars", scalars.clone()),
        ("scalar", s("value")),
    ])));
    let bag = isolated(&array)?;

    let copy = bag.get("obj", Value::Null)?;
    assert_eq!(foo(&object), foo(&copy));
    assert!(!same(&object, &copy));
    assert!(same(&copy, &bag.get("obj", Value::Null)?));

    set_foo(&copy, "baz");
    set_foo(&entry(&bag.get("list", Value::Null)?, 0), "baz");

    let saved = array.get();
    assert_eq!(Some(s("bar")), foo(&entry(&saved, "obj")));
    assert_eq!(Some(s("bar")), foo(&entry(&entry(&saved, "list"), 0)));
    assert_eq!(Some(s("baz")), foo(&bag.get("obj", Value::Null)?));
    assert_eq!(
        Some(s("baz")),
        foo(&entry(&bag.get("list", Value::Null)?, 0))
    );
    assert_eq!(scalars, bag.get("scalars", Value::Null)?);
    assert_eq!(s("value"), bag.get("scalar", Value::Null)?);
    Ok(())
}

#[test]
fn testIsolatedSetSavesTheValueAsPassed() -> TestResult {
    let array = Reference::new(Value::Array(PhpArray::new()));
    let bag = isolated(&array)?;

    let object = StdClass::object(php_array!["foo" => "bar"]);
    let list = Value::Array(PhpArray::list([object.clone()]));
    bag.set("obj", object.clone())?;
    bag.set("list", list.clone())?;
    set_foo(&object, "baz");

    assert!(same(&object, &bag.get("obj", Value::Null)?));
    assert!(same(&list, &bag.get("list", Value::Null)?));
    assert_eq!(Some(s("bar")), foo(&entry(&array.get(), "obj")));
    assert_eq!(Some(s("bar")), foo(&entry(&entry(&array.get(), "list"), 0)));

    bag.set("obj", object.clone())?;

    assert_eq!(Some(s("baz")), foo(&entry(&array.get(), "obj")));
    assert!(!same(&object, &entry(&array.get(), "obj")));
    Ok(())
}

#[test]
fn testIsolatedAllRemoveAndClearReturnTheIsolatedValues() -> TestResult {
    let object = StdClass::object(PhpArray::new());
    let array = Reference::new(Value::Array(map(vec![
        ("obj", object.clone()),
        ("scalar", s("value")),
    ])));
    let bag = isolated(&array)?;

    let copy = bag.get("obj", Value::Null)?;
    assert!(!same(&object, &copy));
    let expected = map(vec![("obj", copy.clone()), ("scalar", s("value"))]);
    assert!(same(
        &Value::Array(expected.clone()),
        &Value::Array(bag.all()?)
    ));
    let iterated: PhpArray = bag
        .get_iterator()?
        .into_iter()
        .map(|(key, value)| (Key::from_bytes(key.as_bytes()), value))
        .collect();
    assert!(same(&Value::Array(expected), &Value::Array(iterated)));
    assert!(same(&copy, &bag.remove("obj")));
    assert_eq!(Value::Array(map(vec![("scalar", s("value"))])), array.get());

    bag.set("obj", object.clone())?;
    let expected = map(vec![("scalar", s("value")), ("obj", object)]);
    assert!(same(&Value::Array(expected), &bag.clear()?));
    assert_eq!(Value::Array(PhpArray::new()), array.get());
    Ok(())
}

#[test]
fn testIsolatedAllCopiesValuesNotReadYet() -> TestResult {
    let object = StdClass::object(PhpArray::new());
    let bag = isolated(&Reference::new(Value::Array(
        php_array!["obj" => object.clone()],
    )))?;

    let all = entry(&Value::Array(bag.all()?), "obj");
    assert!(!same(&object, &all));
    assert!(same(&all, &bag.get("obj", Value::Null)?));
    Ok(())
}

#[test]
fn testIsolatedReplaceAndInitializeDropPreviousValues() -> TestResult {
    let bag = isolated(&Reference::new(Value::Array(PhpArray::new())))?;

    let object = StdClass::object(PhpArray::new());
    bag.set("obj", object.clone())?;
    bag.replace(&php_array!["other" => object.clone()])?;
    assert_eq!(Value::Null, bag.get("obj", Value::Null)?);
    assert!(same(&object, &bag.get("other", Value::Null)?));

    bag.initialize(&Reference::new(Value::Array(
        php_array!["other" => object.clone()],
    )))?;
    assert!(!same(&object, &bag.get("other", Value::Null)?));
    Ok(())
}
