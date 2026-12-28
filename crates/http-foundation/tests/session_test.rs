//! Session/SessionTest.php at symfony/http-foundation v8.2.2. Names and
//! assertions are PHPUnit's; each data set of a provider is a case of the
//! same test. `setUp()` is [`set_up`]. `assertSame()` of objects compares
//! the `Arc`s' addresses.
//!
//! Upstream: symfony/http-foundation Tests/Session/SessionTest.php

use std::sync::atomic::AtomicI64;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::{ArrayObject, StdClass};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_http_foundation::session::attribute::attribute_bag::AttributeBag;
use php2rs_rustfony_http_foundation::session::flash::flash_bag::FlashBag;
use php2rs_rustfony_http_foundation::session::flash_bag_aware_session_interface::FlashBagAwareSessionInterface;
use php2rs_rustfony_http_foundation::session::session_bag_interface::{
    SessionBagInterface, same_bag,
};
use php2rs_rustfony_http_foundation::session::session_bag_proxy::SessionBagProxy;
use php2rs_rustfony_http_foundation::session::session_interface::SessionInterface;
use php2rs_rustfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;
use php2rs_rustfony_http_foundation::session::storage::session_storage_interface::SessionStorageInterface;
use php2rs_rustfony_http_foundation::session::{Data, Session};
use rstest::rstest;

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

fn set_up() -> Result<Session, php2rs_rustfony_http_foundation::exception::Error> {
    let storage = Arc::new(MockArraySessionStorage::default());
    Session::new(
        storage,
        Some(Arc::new(AttributeBag::default())),
        Some(Arc::new(FlashBag::default())),
        None,
    )
}

fn set_provider() -> Vec<(&'static str, Value, PhpArray)> {
    vec![
        ("foo", s("bar"), map(vec![("foo", s("bar"))])),
        (
            "foo.bar",
            s("too much beer"),
            map(vec![("foo.bar", s("too much beer"))]),
        ),
        (
            "great",
            s("symfony is great"),
            map(vec![("great", s("symfony is great"))]),
        ),
    ]
}

#[test]
fn testStart() -> TestResult {
    let session = set_up()?;
    assert_eq!("", session.get_id());
    assert!(session.start()?);
    assert_ne!("", session.get_id());
    Ok(())
}

#[test]
fn testIsStarted() -> TestResult {
    let session = set_up()?;
    assert!(!session.is_started());
    session.start()?;
    assert!(session.is_started());
    Ok(())
}

#[test]
fn testSetId() -> TestResult {
    let session = set_up()?;
    assert_eq!("", session.get_id());
    session.set_id("0123456789abcdef")?;
    session.start()?;
    assert_eq!("0123456789abcdef", session.get_id());
    Ok(())
}

#[test]
fn testSetIdAfterStart() -> TestResult {
    let session = set_up()?;
    session.start()?;
    let id = session.get_id();

    let e = session.set_id(&id).err();
    assert!(e.is_none());

    let e = session
        .set_id("different")
        .err()
        .ok_or("expected a LogicException")?;
    assert!(e.is_a("LogicException"));
    Ok(())
}

#[test]
fn testSetName() -> TestResult {
    let session = set_up()?;
    assert_eq!("MOCKSESSID", session.get_name());
    session.set_name("session.test.com")?;
    session.start()?;
    assert_eq!("session.test.com", session.get_name());
    Ok(())
}

#[test]
fn testGet() -> TestResult {
    let session = set_up()?;
    // tests defaults
    assert_eq!(Value::Null, session.get("foo", Value::Null)?);
    assert_eq!(Value::Int(1), session.get("foo", Value::Int(1))?);
    Ok(())
}

#[test]
fn testSet() -> TestResult {
    for (key, value, _result) in set_provider() {
        let session = set_up()?;
        session.set(key, value.clone())?;
        assert_eq!(value, session.get(key, Value::Null)?, "{key}");
    }
    Ok(())
}

#[test]
fn testHas() -> TestResult {
    for (key, value, _result) in set_provider() {
        let session = set_up()?;
        session.set(key, value)?;
        assert!(session.has(key)?, "{key}");
        assert!(!session.has(&format!("{key}non_value"))?, "{key}");
    }
    Ok(())
}

#[test]
fn testReplace() -> TestResult {
    let session = set_up()?;
    let attributes = map(vec![("happiness", s("be good")), ("symfony", s("awesome"))]);
    session.replace(&attributes)?;
    assert_eq!(attributes, session.all()?);
    session.replace(&PhpArray::new())?;
    assert_eq!(PhpArray::new(), session.all()?);
    Ok(())
}

#[test]
fn testAll() -> TestResult {
    for (key, value, result) in set_provider() {
        let session = set_up()?;
        session.set(key, value)?;
        assert_eq!(result, session.all()?, "{key}");
    }
    Ok(())
}

#[test]
fn testClear() -> TestResult {
    for (key, value, _result) in set_provider() {
        let session = set_up()?;
        session.set("hi", s("fabien"))?;
        session.set(key, value)?;
        session.clear()?;
        assert_eq!(PhpArray::new(), session.all()?, "{key}");
    }
    Ok(())
}

#[test]
fn testRemove() -> TestResult {
    for (key, value, _result) in set_provider() {
        let session = set_up()?;
        session.set("hi.world", s("have a nice day"))?;
        session.set(key, value)?;
        session.remove(key)?;
        assert_eq!(
            map(vec![("hi.world", s("have a nice day"))]),
            session.all()?,
            "{key}"
        );
    }
    Ok(())
}

#[test]
fn testInvalidate() -> TestResult {
    let session = set_up()?;
    session.set("invalidate", Value::Int(123))?;
    session.invalidate(None)?;
    assert_eq!(PhpArray::new(), session.all()?);
    Ok(())
}

#[test]
fn testMigrate() -> TestResult {
    let session = set_up()?;
    session.set("migrate", Value::Int(321))?;
    session.migrate(false, None)?;
    assert_eq!(Value::Int(321), session.get("migrate", Value::Null)?);
    Ok(())
}

#[test]
fn testMigrateDestroy() -> TestResult {
    let session = set_up()?;
    session.set("migrate", Value::Int(333))?;
    session.migrate(true, None)?;
    assert_eq!(Value::Int(333), session.get("migrate", Value::Null)?);
    Ok(())
}

#[test]
fn testSave() -> TestResult {
    let session = set_up()?;
    session.start()?;
    session.save()?;

    assert!(!session.is_started());
    Ok(())
}

#[test]
fn testGetId() -> TestResult {
    let session = set_up()?;
    assert_eq!("", session.get_id());
    session.start()?;
    assert_ne!("", session.get_id());
    Ok(())
}

#[test]
fn testGetFlashBag() -> TestResult {
    // a FlashBagInterface
    set_up()?.get_flash_bag()?;
    Ok(())
}

#[test]
fn testGetIterator() -> TestResult {
    let session = set_up()?;
    let attributes = map(vec![("hello", s("world")), ("symfony", s("rocks"))]);
    for (key, val) in attributes.iter() {
        session.set(
            &String::from_utf8_lossy(
                key.to_value()
                    .to_php_string()
                    .unwrap_or_default()
                    .as_bytes(),
            ),
            val.clone(),
        )?;
    }

    let mut i = 0;
    for (key, val) in session.get_iterator()? {
        assert_eq!(attributes.get(&Key::from_bytes(key.as_bytes())), Some(&val));
        i += 1;
    }

    assert_eq!(attributes.len(), i);
    Ok(())
}

#[test]
fn testGetCount() -> TestResult {
    let session = set_up()?;
    session.set("hello", s("world"))?;
    session.set("symfony", s("rocks"))?;

    assert_eq!(2, session.count()?);
    Ok(())
}

#[test]
fn testGetMeta() -> TestResult {
    // a MetadataBag
    let _bag = set_up()?.get_metadata_bag();
    Ok(())
}

#[test]
fn testIsEmpty() -> TestResult {
    let session = set_up()?;
    assert!(session.is_empty());

    session.set("hello", s("world"))?;
    assert!(!session.is_empty());

    session.remove("hello")?;
    assert!(session.is_empty());

    let flash = session.get_flash_bag()?;
    flash.set("hello", s("world"))?;
    assert!(!session.is_empty());

    flash.get("hello", PhpArray::new())?;
    assert!(session.is_empty());
    Ok(())
}

#[test]
fn testGetBagWithBagImplementingGetBag() -> TestResult {
    let bag = Arc::new(AttributeBag::default());
    bag.set_name("foo");

    let storage = Arc::new(MockArraySessionStorage::default());
    storage.register_bag(bag.clone())?;

    let bag: Arc<dyn SessionBagInterface> = bag;
    assert!(same_bag(
        &bag,
        &Session::new(storage, None, None, None)?.get_bag("foo")?
    ));
    Ok(())
}

#[test]
fn testGetBagWithBagNotImplementingGetBag() -> TestResult {
    let data = Arc::new(Mutex::new(Data::default()));

    let bag = Arc::new(AttributeBag::default());
    bag.set_name("foo");

    let storage = Arc::new(MockArraySessionStorage::default());
    let inner: Arc<dyn SessionBagInterface> = bag.clone();
    storage.register_bag(Arc::new(SessionBagProxy::new(
        inner,
        data,
        Arc::new(AtomicI64::new(0)),
        None,
    )))?;

    let bag: Arc<dyn SessionBagInterface> = bag;
    assert!(same_bag(
        &bag,
        &Session::new(storage, None, None, None)?.get_bag("foo")?
    ));
    Ok(())
}

/// `new Session(new MockArraySessionStorage(), $attributes)`.
fn session_with(attributes: AttributeBag) -> Result<Session, Box<dyn std::error::Error>> {
    Ok(Session::new(
        Arc::new(MockArraySessionStorage::default()),
        Some(Arc::new(attributes)),
        None,
        None,
    )?)
}

fn debug_bag(isolate: bool) -> AttributeBag {
    AttributeBag::new("_sf2_attributes").with_options(isolate, true)
}

/// `$object->foo = $text`.
#[expect(clippy::expect_used, reason = "the tests give a stdClass")]
fn set_foo(object: &Value, text: &str) {
    object
        .as_object()
        .and_then(|object| object.property_store())
        .expect("a stdClass")
        .set("foo", s(text));
}

/// `$array[$key]`.
fn entry(array: &Value, key: impl Into<Key>) -> Value {
    match array {
        Value::Array(array) => array.get(&key.into()).cloned().unwrap_or_default(),
        _ => Value::Null,
    }
}

/// `$session->save()`: the messages of the deprecations.
fn save(session: &Session) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let (saved, deprecations) = symfony_deprecation_contracts::collect(|| session.save());
    saved?;
    Ok(deprecations
        .into_iter()
        .map(|d| String::from_utf8_lossy(&d.message).into_owned())
        .collect())
}

fn changed(name: &str) -> String {
    format!(
        "Since symfony/http-foundation 8.2: Saving changes made to the value of session attribute \"{name}\" without calling \"set()\" afterwards is deprecated; call \"set()\" with the changed value instead."
    )
}

#[test]
fn testSaveReportsChangesMadeWithoutCallingSet() -> TestResult {
    let session = session_with(debug_bag(false))?;

    let object = StdClass::object(php_array!["foo" => "bar"]);
    session.set("set_then_changed", object.clone())?;
    set_foo(&object, "baz");

    let list = PhpArray::list([StdClass::object(PhpArray::new())]);
    session.set("nested", Value::Array(php_array!["list" => list]))?;
    let nested = session.get("nested", Value::Null)?;
    set_foo(&entry(&entry(&nested, "list"), 0), "bar");

    session.set(
        "array_object",
        Value::new_object(ArrayObject::new(php_array![1])),
    )?;
    session
        .get("array_object", Value::Null)?
        .as_object()
        .and_then(|object| object.offset_set(None, Value::Int(2)))
        .ok_or("an ArrayObject")??;

    assert_eq!(
        vec![
            changed("set_then_changed"),
            changed("nested"),
            changed("array_object")
        ],
        save(&session)?
    );
    Ok(())
}

#[test]
fn testSaveReportsChangesMadeToValuesReadFromStorage() -> TestResult {
    let object = StdClass::object(php_array!["foo" => "bar"]);
    let storage = MockArraySessionStorage::default();
    storage.set_session_data(&php_array!["_sf2_attributes" => php_array!["obj" => object]]);
    let session = Session::new(
        Arc::new(storage),
        Some(Arc::new(debug_bag(false))),
        None,
        None,
    )?;

    set_foo(&entry(&Value::Array(session.all()?), "obj"), "baz");

    assert_eq!(vec![changed("obj")], save(&session)?);
    Ok(())
}

/// `provideSessionsThatDoNotReportChanges()`.
#[rstest]
#[case::set_after_change(debug_bag(false), false)]
#[case::not_in_debug_mode(AttributeBag::default(), true)]
#[case::isolated_values(debug_bag(true), true)]
fn testSaveDoesNotReportChanges(
    #[case] attributes: AttributeBag,
    #[case] changed: bool,
) -> TestResult {
    let session = session_with(attributes)?;

    let object = StdClass::object(php_array!["foo" => "bar", "nan" => f64::NAN]);
    session.set("obj", object.clone())?;
    session.set("removed", object.clone())?;
    session.set("untouched", StdClass::object(PhpArray::new()))?;
    session.get("untouched", Value::Null)?;

    set_foo(&object, "baz");
    session.remove("removed")?;
    if !changed {
        session.set("obj", object)?;
    }

    assert_eq!(Vec::<String>::new(), save(&session)?);
    Ok(())
}
