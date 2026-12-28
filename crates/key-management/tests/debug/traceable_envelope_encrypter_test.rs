//! `TraceableEnvelopeEncrypter`.
//!
//! Upstream: symfony/key-management Tests/Debug/TraceableEnvelopeEncrypterTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_key_management::data_collector::{KeyManagementDataCollector, Layer};
use php2rs_rustfony_key_management::debug::TraceableEnvelopeEncrypter;
use php2rs_rustfony_key_management::exception::DECRYPTION_FAILED;
use php2rs_rustfony_key_management::{
    Envelope, EnvelopeCrypter, EnvelopeDecrypterInterface as _, EnvelopeEncrypter,
    EnvelopeEncrypterInterface as _, StoredEnvelopeEncrypter,
};
use symfony_http_kernel::data_collector::LateDataCollectorInterface as _;

use super::assert_not_collected;
use crate::fixtures::{default_store, in_memory};
use crate::support::{assert_throws, at};

fn traceable(
    encrypter: Arc<dyn EnvelopeCrypter>,
) -> (KeyManagementDataCollector, TraceableEnvelopeEncrypter) {
    let collector = KeyManagementDataCollector::new(Vec::new());
    let traceable = TraceableEnvelopeEncrypter::new(encrypter, &collector, "default");
    (collector, traceable)
}

fn self_contained() -> (KeyManagementDataCollector, TraceableEnvelopeEncrypter) {
    traceable(Arc::new(EnvelopeEncrypter::new(in_memory())))
}

fn stored() -> (KeyManagementDataCollector, TraceableEnvelopeEncrypter) {
    let store = Arc::new(default_store());
    traceable(Arc::new(StoredEnvelopeEncrypter::new(store, None)))
}

#[track_caller]
fn assert_printable(text: &Value) {
    let text = text.to_php_string().unwrap();
    assert_ne!(b"", text.as_bytes());
    assert!(text.as_bytes().iter().all(|b| matches!(b, b' '..=b'~')));
}

/// `['encrypt' => 1, 'decrypt' => 1]`.
fn both() -> Value {
    Value::from(php_array!["encrypt" => 1, "decrypt" => 1])
}

#[test]
fn testTheDecoratedEncrypterStaysReachable() {
    let encrypter: Arc<dyn EnvelopeCrypter> = Arc::new(EnvelopeEncrypter::new(in_memory()));
    let (_, traceable) = traceable(encrypter.clone());
    assert!(Arc::ptr_eq(&encrypter, traceable.get_encrypter()));
}

#[test]
fn testTheRoundTripIsForwardedUntouched() {
    let (_, traceable) = self_contained();
    let envelope = traceable.encrypt(b"app", b"hello", b"user:42").unwrap();
    let decrypted = traceable.decrypt(&envelope, b"user:42").unwrap();
    assert_eq!(b"hello", &decrypted[..]);
}

#[test]
fn testASelfContainedEnvelopeIsCollectedUnderItsMasterKey() {
    let (mut collector, traceable) = self_contained();
    let envelope = traceable.encrypt(b"app", b"hello", b"").unwrap();
    traceable.decrypt(&envelope, b"").unwrap();
    collector.late_collect();
    let keys = collector.get_keys();
    assert_eq!(Value::string("app"), at(&keys, "0.label"));
    assert_eq!(
        Value::string(KeyManagementDataCollector::KIND_MASTER_KEY),
        at(&keys, "0.kind")
    );
    assert_eq!(both(), at(&keys, "0.operations"));
    assert_eq!(Value::from(php_array![]), at(&keys, "0.data_keys"));
    assert_eq!(2, collector.get_call_count(Layer::Envelope));
}

#[test]
fn testAStoredEnvelopeIsCollectedUnderItsScope() {
    let (mut collector, traceable) = stored();
    traceable
        .encrypt(b"user.email", b"jane@example.com", b"")
        .unwrap();
    collector.late_collect();
    let keys = collector.get_keys();
    assert_eq!(Value::string("user.email"), at(&keys, "0.label"));
    assert_eq!(
        Value::string(KeyManagementDataCollector::KIND_SCOPE),
        at(&keys, "0.kind")
    );
    assert_eq!(1, at(&keys, "0.data_keys").as_array().unwrap().len());
    assert_printable(&at(&keys, "0.data_keys.0"));
}

#[test]
fn testReadingAPayloadJoinsTheScopeThatWroteIt() {
    let (mut collector, traceable) = stored();
    let envelope = traceable
        .encrypt(b"user.email", b"jane@example.com", b"")
        .unwrap();
    traceable.decrypt(&envelope, b"").unwrap();
    collector.late_collect();
    let keys = collector.get_keys();
    assert_eq!(1, keys.len());
    assert_eq!(both(), at(&keys, "0.operations"));
}

#[test]
fn testAPayloadWrittenBeforeThisRequestIsCollectedUnderItsDataKey() {
    let encrypter = Arc::new(StoredEnvelopeEncrypter::new(
        Arc::new(default_store()),
        None,
    ));
    let envelope = encrypter
        .encrypt(b"user.email", b"jane@example.com", b"")
        .unwrap();
    let (mut collector, traceable) = traceable(encrypter);
    traceable.decrypt(&envelope, b"").unwrap();
    collector.late_collect();
    let keys = collector.get_keys();
    assert_eq!(
        Value::string(KeyManagementDataCollector::KIND_DATA_KEY),
        at(&keys, "0.kind")
    );
    assert_printable(&at(&keys, "0.label"));
    assert_eq!(
        Value::from(php_array!["decrypt" => 1]),
        at(&keys, "0.operations")
    );
}

#[test]
fn testTheContentsAreNotCollected() {
    let (mut collector, traceable) = self_contained();
    let secret = b"correct horse battery staple";
    let envelope = traceable.encrypt(b"app", secret, b"").unwrap();
    traceable.decrypt(&envelope, b"").unwrap();
    collector.late_collect();
    assert_not_collected(&collector, secret);
    assert_not_collected(&collector, envelope.ciphertext.as_bytes());
}

#[test]
fn testAFailureIsCollectedAndRethrown() {
    let (mut collector, traceable) = self_contained();
    let envelope = traceable.encrypt(b"app", b"hello", b"user:42").unwrap();
    let envelope = Envelope::from_bytes(envelope.to_bytes().as_bytes()).unwrap();
    assert_throws(DECRYPTION_FAILED, traceable.decrypt(&envelope, b"user:43"));
    collector.late_collect();
    assert_eq!(
        Value::string(DECRYPTION_FAILED),
        at(&collector.get_keys(), "0.error.class")
    );
    assert_eq!(1, collector.get_error_count());
}
