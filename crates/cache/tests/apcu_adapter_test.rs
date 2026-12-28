//! ApcuAdapterTest.php at symfony/cache: `new ApcuAdapter($namespace,
//! $defaultLifetime)` over this process's `APCu` store (`php_apcu`), with
//! the AdapterTestCase.php tests it inherits (`adapter_test_case`).
//! Upstream's pools use the class name as namespace; here each test has a
//! namespace of its own, since Rust runs the tests in parallel on the one
//! store. The PHP oracle is php:8.4.27-cli with `APCu` 5.1.28 and
//! `apc.enable_cli=1`.
//!
//! Upstream: symfony/cache Tests/Adapter/ApcuAdapterTest.php Tests/Adapter/AdapterTestCase.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpString, Value};
use php2rs_rustfony_cache::apcu_adapter::ApcuAdapter;
use php2rs_rustfony_cache::marshaller::{Marshalled, MarshallerInterface};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable};

use crate::adapter_test_case as cases;
use crate::redis_adapter_test::namespace;

/// `str_replace('\\', '.', __CLASS__)`.
const CLASS: &str = "Symfony.Component.Cache.Tests.Adapter.ApcuAdapterTest";

/// `createCachePool($defaultLifetime)`.
struct Case;

impl cases::Case for Case {
    type Pool = ApcuAdapter;

    const LABEL: &'static str = "apcu";
    const TIME_SENSITIVE: bool = false;

    fn create(dir: &[u8], default_lifetime: i64) -> ApcuAdapter {
        ApcuAdapter::create(&namespace(CLASS, dir), default_lifetime, None, None).unwrap()
    }
}

#[test]
fn testGet() {
    cases::test_get::<Case>();
}

#[test]
fn testRecursiveGet() {
    cases::test_recursive_get::<Case>();
}

#[test]
fn testDontSaveWhenAskedNotTo() {
    cases::test_dont_save_when_asked_not_to::<Case>();
}

#[test]
fn testGetMetadata() {
    cases::test_get_metadata::<Case>();
}

#[test]
fn testGetReportsFailedSaves() {
    cases::test_get_reports_failed_saves::<Case>();
}

#[test]
fn testNotUnserializable() {
    cases::test_not_unserializable::<Case>();
}

#[test]
fn testClearPrefix() {
    cases::test_clear_prefix::<Case>();
}

#[test]
fn testClearPrefixWithUnderscore() {
    cases::test_clear_prefix_with_underscore::<Case>();
}

#[test]
fn testClearWithInvalidPrefix() {
    cases::test_clear_with_invalid_prefix::<Case>();
}

#[test]
fn testWeirdDataMatchingMetadataWrappedValues() {
    cases::test_weird_data_matching_metadata_wrapped_values::<Case>();
}

#[test]
fn testInvalidKeyWithoutAssertions() {
    cases::test_invalid_key_without_assertions::<Case>();
}

#[test]
fn testNullByteInKey() {
    cases::test_null_byte_in_key::<Case>();
}

#[test]
fn testNumericKeysWorkAfterMemoryLeakPrevention() {
    cases::test_numeric_keys_work_after_memory_leak_prevention::<Case>();
}

#[test]
fn testErrorsDontInvalidate() {
    cases::test_errors_dont_invalidate::<Case>();
}

#[test]
fn testNamespaces() {
    cases::test_namespaces::<Case>();
}

#[test]
fn testUnserializable() {
    let pool = Case::create_named("testUnserializable");

    let mut item = pool.get_item(b"foo").unwrap();
    item.set(php2rs_compatibility_tools::value::object::Closure::object(
        |_| Value::Null,
    ));

    assert!(!pool.save(&item));

    let item = pool.get_item(b"foo").unwrap();
    assert!(!item.is_hit());
}

#[test]
fn testVersion() {
    let namespace = format!("{CLASS}.testVersion");

    let pool1 = ApcuAdapter::create(namespace.as_bytes(), 0, Some(b"p1"), None).unwrap();

    let mut item = pool1.get_item(b"foo").unwrap();
    assert!(!item.is_hit());
    assert!(pool1.save(item.set(Value::from("bar"))));

    let item = pool1.get_item(b"foo").unwrap();
    assert!(item.is_hit());
    assert!(item.get().identical(&Value::from("bar")));

    let pool2 = ApcuAdapter::create(namespace.as_bytes(), 0, Some(b"p2"), None).unwrap();

    let item = pool2.get_item(b"foo").unwrap();
    assert!(!item.is_hit());
    assert!(item.get().identical(&Value::Null));

    let item = pool1.get_item(b"foo").unwrap();
    assert!(!item.is_hit());
    assert!(item.get().identical(&Value::Null));
}

#[test]
fn testNamespace() {
    let namespace = format!("{CLASS}.testNamespace");

    let pool1 =
        ApcuAdapter::create(format!("{namespace}_1").as_bytes(), 0, Some(b"p1"), None).unwrap();

    let mut item = pool1.get_item(b"foo").unwrap();
    assert!(!item.is_hit());
    assert!(pool1.save(item.set(Value::from("bar"))));

    let item = pool1.get_item(b"foo").unwrap();
    assert!(item.is_hit());
    assert!(item.get().identical(&Value::from("bar")));

    let pool2 =
        ApcuAdapter::create(format!("{namespace}_2").as_bytes(), 0, Some(b"p1"), None).unwrap();

    let item = pool2.get_item(b"foo").unwrap();
    assert!(!item.is_hit());
    assert!(item.get().identical(&Value::Null));

    let item = pool1.get_item(b"foo").unwrap();
    assert!(item.is_hit());
    assert!(item.get().identical(&Value::from("bar")));
}

/// `testWithCliSapi()`: on the command line (where `APCu` is always on
/// here), getting and saving an item raises no error.
#[test]
fn testWithCliSapi() {
    let ((), errors) = php2rs_compatibility_tools::value::error_handler::collect(|| {
        let pool =
            ApcuAdapter::create(format!("{CLASS}.testWithCliSapi").as_bytes(), 0, None, None)
                .unwrap();
        pool.set_logger(Arc::new(psr_log::NullLogger));

        let mut item = pool.get_item(b"foo").unwrap();
        let _ = item.is_hit();
        pool.save(item.set(Value::from("bar")));
    });
    assert_eq!(0, errors.len());
}

/// `$this->createMock(MarshallerInterface::class)` with the calls it
/// expects once each.
#[derive(Debug, Default)]
struct MockMarshaller {
    namespace: String,
    marshalled: Mutex<u32>,
    unmarshalled: Mutex<u32>,
}

impl MarshallerInterface for MockMarshaller {
    fn marshall(&self, values: &[(Vec<u8>, Value)]) -> Result<Marshalled, Throwable> {
        *self.marshalled.lock().unwrap() += 1;
        let id = format!("{}:foo", self.namespace).into_bytes();
        // ->with([$namespace.':foo' => 'bar'])
        assert_eq!(1, values.len());
        assert_eq!(id, values[0].0);
        assert!(values[0].1.identical(&Value::from("bar")));
        Ok((vec![(id, PhpString::from("bar_serialized"))], Vec::new()))
    }

    fn unmarshall(&self, value: &[u8]) -> Result<Value, Throwable> {
        *self.unmarshalled.lock().unwrap() += 1;
        assert_eq!(b"bar_serialized", value);
        Ok(Value::from("bar"))
    }
}

#[test]
fn testCacheItemValueRunsThroughMarshaller() {
    let namespace = format!("{CLASS}.testCacheItemValueRunsThroughMarshaller");
    let marshaller = Arc::new(MockMarshaller {
        namespace: namespace.clone(),
        ..MockMarshaller::default()
    });

    let pool = ApcuAdapter::create(
        namespace.as_bytes(),
        0,
        Some(b"p1"),
        Some(marshaller.clone() as Arc<dyn MarshallerInterface>),
    )
    .unwrap();

    let mut item = pool.get_item(b"foo").unwrap();
    assert!(!item.is_hit());
    assert!(pool.save(item.set(Value::from("bar"))));

    let item = pool.get_item(b"foo").unwrap();
    assert!(item.is_hit());
    assert!(item.get().identical(&Value::from("bar")));

    assert_eq!(1, *marshaller.marshalled.lock().unwrap());
    assert_eq!(1, *marshaller.unmarshalled.lock().unwrap());
}

impl Case {
    /// `createCachePool()` for a test of this file.
    fn create_named(test: &str) -> ApcuAdapter {
        ApcuAdapter::create(format!("{CLASS}.{test}").as_bytes(), 0, None, None).unwrap()
    }
}
