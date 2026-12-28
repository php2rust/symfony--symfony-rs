//! Port of Flow/DataStorage/SessionDataStorageTest.php.
//!
//! Upstream: symfony/form Tests/Flow/DataStorage/SessionDataStorageTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, Value};
use php2rs_rustfony_form::flow::data_storage::DataStorageInterface;
use php2rs_rustfony_form::flow::session_data_storage::SessionDataStorage;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::session::Session;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;

use crate::common::{equals, object, property};

type Result<T = (), E = Box<dyn std::error::Error>> = std::result::Result<T, E>;

/// `setUp()`.
struct Test {
    storage: SessionDataStorage,
    session: Arc<dyn SessionInterface>,
}

fn set_up() -> Result<Test> {
    let session: Arc<dyn SessionInterface> = Arc::new(Session::new(
        Arc::new(MockArraySessionStorage::new("MOCKSESSID", None)),
        None,
        None,
        None,
    )?);
    let mut request = Request::new(Parameters::default())?;
    request.set_session(Arc::clone(&session));

    let request_stack = RequestStack::default();
    request_stack.push(Handle::new(request));

    Ok(Test {
        storage: SessionDataStorage::new("test_key", request_stack),
        session,
    })
}

/// `$object->$name = $value`.
fn set(object: &Value, name: &str, value: Value) {
    if let Some(store) = object.as_object().and_then(|o| o.property_store()) {
        store.set(name, value);
    }
}

/// `$data = new \stdClass(); $data->name = 'John'; $data->nested = new
/// \stdClass(); $data->nested->value = 'original';`
fn nested_data() -> Value {
    let data = object(arr!["name" => "John"]);
    set(&data, "nested", object(arr!["value" => "original"]));
    data
}

#[test]
fn testSaveAndLoad() -> Result {
    let test = set_up()?;
    let data = object(arr!["name" => "John"]);

    test.storage.save(&data)?;

    let loaded = test.storage.load(Value::Null)?;
    assert!(equals(&data, &loaded));
    Ok(())
}

#[test]
fn testLoadReturnsDefaultWhenEmpty() -> Result {
    let test = set_up()?;
    let default = object(arr!["name" => "default"]);

    let loaded = test.storage.load(default.clone())?;
    assert!(default.identical(&loaded));
    Ok(())
}

#[test]
fn testLoadReturnsCopyDecoupledFromSession() -> Result {
    let test = set_up()?;
    let data = nested_data();

    test.storage.save(&data)?;

    let loaded = test.storage.load(Value::Null)?;

    // The loaded data should be equal but not the same instance
    assert!(equals(&data, &loaded));
    assert!(!data.identical(&loaded));

    // Modifying the loaded data should NOT affect the session data
    set(&loaded, "name", Value::from("Modified"));
    set(
        &property(&loaded, "nested"),
        "value",
        Value::from("modified"),
    );

    let reloaded = test.storage.load(Value::Null)?;
    assert_eq!(Value::from("John"), property(&reloaded, "name"));
    assert_eq!(
        Value::from("original"),
        property(&property(&reloaded, "nested"), "value")
    );
    Ok(())
}

#[test]
fn testLoadReturnsCopyOfObjectNotWrappedInDeepCloner() -> Result {
    let test = set_up()?;
    let data = nested_data();

    test.session.set("test_key", data.clone())?;

    let loaded = test.storage.load(Value::Null)?;

    assert!(equals(&data, &loaded));
    assert!(!data.identical(&loaded));

    set(&loaded, "name", Value::from("Modified"));
    set(
        &property(&loaded, "nested"),
        "value",
        Value::from("modified"),
    );

    let stored = test.session.get("test_key", Value::Null)?;
    assert_eq!(Value::from("John"), property(&stored, "name"));
    assert_eq!(
        Value::from("original"),
        property(&property(&stored, "nested"), "value")
    );
    Ok(())
}

#[test]
fn testSaveDecouplesDataFromCallerReference() -> Result {
    let test = set_up()?;
    let data = nested_data();

    test.storage.save(&data)?;

    // Mutating the original object after save should NOT affect stored data
    set(&data, "name", Value::from("Modified"));
    set(&property(&data, "nested"), "value", Value::from("modified"));

    let loaded = test.storage.load(Value::Null)?;
    assert_eq!(Value::from("John"), property(&loaded, "name"));
    assert_eq!(
        Value::from("original"),
        property(&property(&loaded, "nested"), "value")
    );
    Ok(())
}

#[test]
fn testClear() -> Result {
    let test = set_up()?;
    let data = object(arr!["name" => "John"]);

    test.storage.save(&data)?;
    test.storage.clear()?;

    let loaded = test.storage.load(Value::Null)?;
    assert_eq!(Value::Null, loaded);
    Ok(())
}
