//! `TraceableDataKeyStore`.
//!
//! Upstream: symfony/key-management Tests/Debug/TraceableDataKeyStoreTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_key_management::DataKeyStoreInterface;
use php2rs_rustfony_key_management::data_collector::{KeyManagementDataCollector, Layer};
use php2rs_rustfony_key_management::debug::TraceableDataKeyStore;
use php2rs_rustfony_key_management::exception::DATA_KEY_NOT_FOUND;
use symfony_http_kernel::data_collector::LateDataCollectorInterface as _;

use crate::fixtures::default_store;
use crate::support::{assert_throws, at};

fn setup() -> (
    KeyManagementDataCollector,
    Arc<dyn DataKeyStoreInterface>,
    TraceableDataKeyStore,
) {
    let collector = KeyManagementDataCollector::new(Vec::new());
    let store: Arc<dyn DataKeyStoreInterface> = Arc::new(default_store());
    let traceable = TraceableDataKeyStore::new(store.clone(), &collector, "store");
    (collector, store, traceable)
}

#[test]
fn testTheHandleIsForwardedUntouched() {
    let (_, store, traceable) = setup();
    let handle = traceable.current(b"user.email").unwrap();
    let stored = store.get(handle.reference.as_bytes()).unwrap();
    assert_eq!(handle.reference, stored.reference);
    assert!(!handle.is_released());
}

/// The type has no `RewrappableDataKeyStoreInterface`; the store that it
/// decorates does.
#[test]
fn testTheAdministrationHalfIsNotClaimed() {
    let (_, store, traceable) = setup();
    assert!(Arc::ptr_eq(&store, traceable.get_store()));
}

#[test]
fn testTheScopeAndItsDataKeysAreCollected() {
    let (mut collector, _, traceable) = setup();
    let handle = traceable.current(b"user.email").unwrap();
    traceable.get(handle.reference.as_bytes()).unwrap();
    collector.late_collect();
    let keys = collector.get_keys();
    assert_eq!(Value::string("user.email"), at(&keys, "0.label"));
    assert_eq!(
        Value::string(KeyManagementDataCollector::KIND_SCOPE),
        at(&keys, "0.kind")
    );
    assert_eq!(
        Value::from(php_array!["current" => 1, "get" => 1]),
        at(&keys, "0.operations")
    );
    assert_eq!(1, at(&keys, "0.data_keys").as_array().unwrap().len());
    assert_eq!(2, collector.get_call_count(Layer::Store));
    let services = collector.get_services();
    assert_eq!(Value::Int(2), at(&services, "store.store.ops"));
}

#[test]
fn testAKeyThisRequestNeverCreatedIsCollectedUnderItsReference() {
    let (mut collector, store, traceable) = setup();
    let reference = store.current(b"user.email").unwrap().reference.clone();
    traceable.get(reference.as_bytes()).unwrap();
    collector.late_collect();
    let keys = collector.get_keys();
    assert_eq!(
        Value::string(KeyManagementDataCollector::KIND_DATA_KEY),
        at(&keys, "0.kind")
    );
    assert_eq!(
        Value::from(php_array!["get" => 1]),
        at(&keys, "0.operations")
    );
}

#[test]
fn testAFailureIsCollectedAndRethrown() {
    let (mut collector, _, traceable) = setup();
    let missing = b"00000000-0000-0000-0000-000000000000";
    assert_throws(DATA_KEY_NOT_FOUND, traceable.get(missing));
    collector.late_collect();
    assert_eq!(
        Value::string(DATA_KEY_NOT_FOUND),
        at(&collector.get_keys(), "0.error.class")
    );
    assert_eq!(1, collector.get_error_count());
}
