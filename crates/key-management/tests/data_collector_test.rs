//! `KeyManagementDataCollector`.
//!
//! Upstream: symfony/key-management Tests/DataCollector/KeyManagementDataCollectorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_key_management::data_collector::{KeyManagementDataCollector, Layer};
use php2rs_rustfony_key_management::debug::{
    TraceableDataKeyStore, TraceableEnvelopeEncrypter, TraceableKms,
};
use php2rs_rustfony_key_management::exception::DECRYPTION_FAILED;
use php2rs_rustfony_key_management::{
    DataKeyGeneratorInterface, DataKeyStoreInterface as _, EncrypterInterface as _,
    EnvelopeDecrypterInterface as _, EnvelopeEncrypter, EnvelopeEncrypterInterface as _,
    StoredEnvelopeEncrypter,
};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{
    DataCollectorInterface as _, LateDataCollectorInterface as _,
};

use crate::fixtures::{RemoteKms, default_store, in_memory, store};
use crate::support::{assert_throws, at};

fn collector(clients: &[&str]) -> KeyManagementDataCollector {
    KeyManagementDataCollector::new(clients.iter().map(|name| (*name).into()).collect())
}

/// `TraceableKms::wrap(new InMemoryKms(), $collector, 'default')`.
fn traced(collector: &KeyManagementDataCollector) -> Arc<dyn DataKeyGeneratorInterface> {
    let kms = TraceableKms::wrap(in_memory(), collector, "default");
    Arc::new(kms.generator().unwrap())
}

fn envelopes(collector: &KeyManagementDataCollector) -> TraceableEnvelopeEncrypter {
    let encrypter = Arc::new(EnvelopeEncrypter::new(traced(collector)));
    TraceableEnvelopeEncrypter::new(encrypter, collector, "default")
}

/// The rows of `getKeys()` with a value.
fn rows(collector: &KeyManagementDataCollector, field: &str, value: &str) -> Vec<PhpArray> {
    let keys = collector.get_keys();
    keys.values()
        .map(|row| row.as_array().unwrap().clone())
        .filter(|row| at(row, field) == Value::string(value))
        .collect()
}

fn float(value: &Value) -> f64 {
    let Value::Float(value) = value else {
        panic!("not a float: {value:?}");
    };
    *value
}

#[track_caller]
fn assert_time(expected: f64, time: f64) {
    assert!((expected - time).abs() < f64::EPSILON, "{expected} {time}");
}

#[test]
fn testItIsNamedAfterTheConfigurationSection() {
    assert_eq!("key_management", collector(&[]).get_name());
}

#[test]
fn testNothingIsReportedWhenNothingWasCalled() {
    let mut collector = collector(&["default", "aws"]);
    collector.collect(&Request::default(), &Response::default(), None);
    collector.late_collect();
    assert_eq!(PhpArray::new(), collector.get_callers());
    assert_eq!(PhpArray::new(), collector.get_keys());
    assert_eq!(0, collector.get_operation_count());
    assert_time(0.0, collector.get_total_time());
    assert_eq!(php_array!["default", "aws"], collector.get_clients());
}

#[test]
fn testAThousandOperationsFoldIntoAsManyRowsAsThereAreScopes() {
    let mut collector = collector(&["default"]);
    let store = Arc::new(store([("default", traced(&collector))], "default"));
    let store = Arc::new(TraceableDataKeyStore::new(store, &collector, "store"));
    let encrypter = Arc::new(StoredEnvelopeEncrypter::new(store, None));
    let encrypter = TraceableEnvelopeEncrypter::new(encrypter, &collector, "stored");

    let mut envelopes = Vec::new();
    for _ in 0..50 {
        for field in 1..=10 {
            let scope = format!("customer.field{field}");
            envelopes.push(encrypter.encrypt(scope.as_bytes(), b"value", b"").unwrap());
        }
    }
    for envelope in &envelopes {
        encrypter.decrypt(envelope, b"").unwrap();
    }
    collector.late_collect();

    // 2000 envelope and store operations, and the ten data keys
    assert_eq!(2010, collector.get_operation_count());
    // one row for each scope, and one for the master key
    assert_eq!(11, collector.get_keys().len());
    assert_eq!(2, collector.get_callers().len());
    assert_eq!(10, collector.get_call_count(Layer::Kms));
    let scope = &rows(&collector, "label", "customer.field1")[0];
    assert_eq!(Value::Int(50), at(scope, "operations.encrypt"));
    assert_eq!(Value::Int(50), at(scope, "operations.decrypt"));
    assert_eq!(1, at(scope, "data_keys").as_array().unwrap().len());
}

/// PHP also measures the memory: here the number of rows shows that it
/// does not grow with the number of calls.
#[test]
fn testWhatIsHeldIsBoundedByTheCallSitesAndTheKeys() {
    let mut collector = collector(&[]);
    let encrypter = envelopes(&collector);
    encrypter.encrypt(b"app", b"hello", b"").unwrap();
    for _ in 0..20000 {
        encrypter.encrypt(b"app", b"hello", b"").unwrap();
    }
    collector.late_collect();
    assert_eq!(2, collector.get_callers().len());
    assert_eq!(1, collector.get_keys().len());
    assert_eq!(40002, collector.get_operation_count());
}

#[test]
fn testAFailureCrossingSeveralLayersIsCountedOnce() {
    let mut collector = collector(&[]);
    let encrypter = envelopes(&collector);
    let envelope = encrypter.encrypt(b"app", b"hello", b"user:42").unwrap();
    assert_throws(DECRYPTION_FAILED, encrypter.decrypt(&envelope, b"user:43"));
    collector.late_collect();
    assert_eq!(4, collector.get_operation_count());
    assert_eq!(1, collector.get_error_count());
}

#[test]
fn testAScopeTooLongToPrintIsOneRowWhetherWrittenOrRead() {
    let mut collector = collector(&[]);
    let store = Arc::new(default_store());
    let store = Arc::new(TraceableDataKeyStore::new(store, &collector, "store"));
    let encrypter = Arc::new(StoredEnvelopeEncrypter::new(store, None));
    let encrypter = TraceableEnvelopeEncrypter::new(encrypter, &collector, "stored");
    let envelope = encrypter.encrypt(&[b's'; 70], b"hello", b"").unwrap();
    encrypter.decrypt(&envelope, b"").unwrap();
    collector.late_collect();
    let scopes = rows(&collector, "kind", KeyManagementDataCollector::KIND_SCOPE);
    assert_eq!(1, scopes.len());
    assert_eq!(Value::Int(1), at(&scopes[0], "operations.encrypt"));
    assert_eq!(Value::Int(1), at(&scopes[0], "operations.decrypt"));
}

#[test]
fn testTheTimeOfANestedCallIsNotCountedTwice() {
    let mut collector = collector(&[]);
    envelopes(&collector)
        .encrypt(b"app", b"hello", b"")
        .unwrap();
    collector.late_collect();
    let services = collector.get_services();
    let envelope = float(&at(&services, "envelope.default.time"));
    let generate = float(&at(&services, "kms.default.time"));
    assert_time(envelope, collector.get_total_time());
    assert_time(generate, collector.get_kms_time());
    assert!(generate > 0.0);
}

#[test]
fn testACallSiteReportsEveryLayerItWentThrough() {
    let mut collector = collector(&[]);
    let store = Arc::new(store([("default", traced(&collector))], "default"));
    let store = TraceableDataKeyStore::new(store, &collector, "store");
    store.current(b"user.email").unwrap();
    collector.late_collect();
    let callers = collector.get_callers();
    assert_eq!(Value::string(file!()), at(&callers, "0.file"));
    assert_eq!(Value::Int(2), at(&callers, "0.ops"));
    assert_eq!(Value::Int(1), at(&callers, "0.layers.store"));
    assert_eq!(Value::Int(1), at(&callers, "0.layers.kms"));
    assert_eq!(
        Value::from(php_array!["app", "user.email"]),
        at(&callers, "0.keys")
    );
}

#[test]
fn testWhatLeftTheProcessIsToldApartFromWhatDidNot() {
    let mut collector = collector(&["local", "remote"]);
    let local = TraceableKms::wrap(in_memory(), &collector, "local");
    let remote = TraceableKms::wrap(Arc::new(RemoteKms), &collector, "remote");
    local.encrypt(b"app", b"hello", b"").unwrap();
    remote.encrypt(b"app", b"hello", b"").unwrap();
    collector.late_collect();
    let services = collector.get_services();
    assert_eq!(Value::Int(1), at(&services, "kms.local.origins.core"));
    assert_eq!(Value::Int(1), at(&services, "kms.remote.origins.bridge"));
}

#[test]
fn testResetDropsWhatWasCollected() {
    let mut collector = collector(&["default"]);
    let kms = TraceableKms::wrap(in_memory(), &collector, "default");
    kms.encrypt(b"app", b"hello", b"").unwrap();
    collector.late_collect();
    collector.reset();
    assert_eq!(0, collector.get_operation_count());
    collector.late_collect();
    assert_eq!(PhpArray::new(), collector.get_keys());
    assert_time(0.0, collector.get_total_time());
}
