//! `TraceableKms`.
//!
//! Upstream: symfony/key-management Tests/Debug/TraceableKmsTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_key_management::data_collector::{KeyManagementDataCollector, Layer};
use php2rs_rustfony_key_management::debug::TraceableKms;
use php2rs_rustfony_key_management::exception::DECRYPTION_FAILED;
use php2rs_rustfony_key_management::test::InMemoryKms;
use php2rs_rustfony_key_management::{
    Ciphertext, DataKeyGeneratorInterface as _, DecrypterInterface as _, EncrypterInterface as _,
    KmsInterface,
};
use symfony_http_kernel::data_collector::LateDataCollectorInterface as _;

use super::assert_not_collected;
use crate::fixtures::{EncryptOnlyKms, UnreachableKms, in_memory};
use crate::support::{assert_throws, at};

const SECRET: &str = "correct horse battery staple";

fn collector() -> KeyManagementDataCollector {
    KeyManagementDataCollector::new(vec!["default".into()])
}

fn setup() -> (KeyManagementDataCollector, TraceableKms) {
    let collector = collector();
    let traceable = TraceableKms::wrap(in_memory(), &collector, "default");
    (collector, traceable)
}

#[test]
fn testTheDataKeyCapabilityIsMirrored() {
    let (_, traceable) = setup();
    assert!(traceable.generator().is_some());
    assert!(Arc::new(traceable).data_key_kms().is_some());
}

#[test]
fn testTheDataKeyCapabilityIsNotInventedOverABackendDecliningIt() {
    let traceable = TraceableKms::wrap(Arc::new(EncryptOnlyKms), &collector(), "default");
    assert!(traceable.generator().is_none());
    assert!(Arc::new(traceable).data_key_kms().is_none());
}

#[test]
fn testTheDecoratedBackendStaysReachable() {
    let kms: Arc<dyn KmsInterface> = in_memory();
    let traceable = TraceableKms::wrap(kms.clone(), &collector(), "default");
    assert!(Arc::ptr_eq(&kms, traceable.get_kms()));
}

#[test]
fn testTheRoundTripIsForwardedUntouched() {
    let (_, traceable) = setup();
    let ciphertext = traceable.encrypt(b"app", b"hello", b"user:42").unwrap();
    let decrypted = traceable.decrypt(&ciphertext, b"user:42").unwrap();
    assert_eq!(b"hello", &decrypted[..]);
}

#[test]
fn testEncryptionIsCollected() {
    let (mut collector, traceable) = setup();
    traceable.encrypt(b"app", b"hello", b"user:42").unwrap();
    collector.late_collect();
    let keys = collector.get_keys();
    assert_eq!(Value::string("app"), at(&keys, "0.label"));
    assert_eq!(
        Value::string(KeyManagementDataCollector::KIND_MASTER_KEY),
        at(&keys, "0.kind")
    );
    assert_eq!(
        Value::from(php_array!["encrypt" => 1]),
        at(&keys, "0.operations")
    );
    assert_eq!(
        Value::from(php_array![InMemoryKms::CLASS]),
        at(&keys, "0.backends")
    );
    assert_eq!(Value::Int(1), at(&keys, "0.aad"));
    assert_eq!(Value::Int(5), at(&keys, "0.in"));
    assert!(matches!(at(&keys, "0.out"), Value::Int(1..)));
    let services = collector.get_services();
    assert_eq!(Value::Int(1), at(&services, "kms.default.ops"));
    assert_eq!(1, collector.get_call_count(Layer::Kms));
    assert_eq!(5, collector.get_bytes_in());
}

#[test]
fn testTheCallSiteIsCollected() {
    let (mut collector, traceable) = setup();
    traceable.encrypt(b"app", b"hello", b"").unwrap();
    collector.late_collect();
    let callers = collector.get_callers();
    assert_eq!(Value::string(file!()), at(&callers, "0.file"));
    assert_eq!(
        Value::string("traceable_kms_test.rs"),
        at(&callers, "0.name")
    );
    assert_eq!(Value::from(php_array!["app"]), at(&callers, "0.keys"));
    assert_eq!(Value::Int(1), at(&callers, "0.layers.kms"));
}

#[test]
fn testDataKeyGenerationIsCollected() {
    let (mut collector, traceable) = setup();
    let generator = traceable.generator().unwrap();
    let data_key = generator.generate_data_key(b"app", 16, b"").unwrap();
    generator.unwrap_data_key(&data_key.wrapped, b"").unwrap();
    collector.late_collect();
    let keys = collector.get_keys();
    assert_eq!(Value::string("app"), at(&keys, "0.label"));
    assert_eq!(
        Value::from(php_array!["generate_data_key" => 1, "unwrap_data_key" => 1]),
        at(&keys, "0.operations")
    );
    assert_eq!(2, collector.get_call_count(Layer::Kms));
}

#[test]
fn testDataKeyWrappingIsCollectedWithoutTheKey() {
    let (mut collector, traceable) = setup();
    let generator = traceable.generator().unwrap();
    generator
        .wrap_data_key(b"app", SECRET.as_bytes(), b"user:42")
        .unwrap();
    collector.late_collect();
    let keys = collector.get_keys();
    assert_eq!(
        Value::from(php_array!["wrap_data_key" => 1]),
        at(&keys, "0.operations")
    );
    assert_eq!(Value::Int(1), at(&keys, "0.aad"));
    assert_eq!(Value::Int(28), at(&keys, "0.in"));
    assert!(matches!(at(&keys, "0.out"), Value::Int(1..)));
    assert_not_collected(&collector, SECRET.as_bytes());
}

#[test]
fn testADataKeyWrappingFailureIsCollectedAndRethrown() {
    let mut collector = collector();
    let traceable = TraceableKms::wrap(Arc::new(UnreachableKms::new()), &collector, "default");
    let generator = traceable.generator().unwrap();
    let error = generator
        .wrap_data_key(b"app", b"a data key", b"")
        .unwrap_err();
    assert_eq!(b"The backend is down.", error.message.as_bytes());
    collector.late_collect();
    assert_eq!(
        Value::string("RuntimeException"),
        at(&collector.get_keys(), "0.error.class")
    );
}

#[test]
fn testNeitherThePlaintextNorTheCiphertextIsCollected() {
    let (mut collector, traceable) = setup();
    let ciphertext = traceable.encrypt(b"app", SECRET.as_bytes(), b"").unwrap();
    traceable.decrypt(&ciphertext, b"").unwrap();
    collector.late_collect();
    assert_not_collected(&collector, SECRET.as_bytes());
    assert_not_collected(&collector, ciphertext.blob.as_bytes());
}

#[test]
fn testTheAadIsCountedAndNotKept() {
    let (mut collector, traceable) = setup();
    traceable.encrypt(b"app", b"hello", b"tenant:acme").unwrap();
    traceable.encrypt(b"app", b"hello", b"").unwrap();
    collector.late_collect();
    assert_eq!(Value::Int(1), at(&collector.get_keys(), "0.aad"));
    assert_not_collected(&collector, b"tenant:acme");
}

#[test]
fn testAFailureIsCollectedAndRethrown() {
    let (mut collector, traceable) = setup();
    let ciphertext = Ciphertext::new("not-a-ciphertext", "app");
    assert_throws(DECRYPTION_FAILED, traceable.decrypt(&ciphertext, b""));
    collector.late_collect();
    let keys = collector.get_keys();
    assert_eq!(Value::Int(1), at(&keys, "0.errors"));
    assert_eq!(Value::string(DECRYPTION_FAILED), at(&keys, "0.error.class"));
    assert_eq!(1, collector.get_error_count());
}
