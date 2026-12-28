//! ContractsTraitTest.php at symfony/cache. Each test has its own
//! directory, as the tests run in parallel.
//!
//! Upstream: symfony/cache Tests/Traits/ContractsTraitTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_cache::FilesystemAdapter;
use php2rs_rustfony_cache::exception::Exception;
use php2rs_rustfony_cache::value_wrapper::ValueWrapper;
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use psr_log::{Context, ContextValue, LogLevel, LoggerInterface};
use symfony_cache_contracts::{
    CacheInterface, ItemInterface, METADATA_CTIME, METADATA_EXPIRY, METADATA_TAGS,
};

use crate::adapter_test_case::{FilesystemCase, Pool, create_cache_pool};

/// `createPool()`.
fn create_pool(test: &str) -> Pool<FilesystemAdapter> {
    create_cache_pool::<FilesystemCase>(&format!("contracts-trait-{test}"))
}

/// `new $wrapper($value, [METADATA_EXPIRY => $expiry, METADATA_CTIME =>
/// 50])`, with the tags when there are any.
pub fn wrapped(value: &str, expiry: i64, tags: &[&str]) -> Value {
    let mut metadata = PhpArray::new();
    metadata.insert(METADATA_EXPIRY, Value::Int(expiry));
    metadata.insert(METADATA_CTIME, Value::Int(50));
    if !tags.is_empty() {
        metadata.insert(METADATA_TAGS, tag_list(tags));
    }
    ValueWrapper::new(Value::from(value), metadata).into_value()
}

/// `['bar' => 'bar']`.
pub fn tag_list(tags: &[&str]) -> Value {
    let mut list = PhpArray::new();
    for tag in tags {
        list.insert(*tag, Value::from(*tag));
    }
    Value::Array(list)
}

/// `saveWrapped($pool, $value, $expiry, $tags)`.
fn save_wrapped(pool: &FilesystemAdapter, value: &str, expiry: i64, tags: &[&str]) {
    let mut item = pool.get_item(b"foo").unwrap();
    item.set(wrapped(value, expiry, tags));
    pool.save(&item);
}

#[test]
fn testGetReturnsHitWithItsMetadata() {
    let pool = create_pool("testGetReturnsHitWithItsMetadata");
    save_wrapped(
        &pool,
        "cached",
        php2rs_compatibility_tools::value::clock::time() + 1000,
        &["bar"],
    );
    let expected = pool.get_item(b"foo").unwrap().get_metadata();

    let mut metadata = PhpArray::new();
    let got = pool
        .get(
            b"foo",
            &mut |_, _| panic!("Callback should not be called on a hit"),
            None,
            &mut metadata,
        )
        .unwrap();
    assert_eq!(Value::from("cached"), got);
    assert_eq!(expected, metadata);
    assert_eq!(
        Some(&tag_list(&["bar"])),
        metadata.get(&Key::from(METADATA_TAGS))
    );
}

/// `new class extends AbstractLogger`: the level, the message and
/// `$context['key']`.
#[derive(Default)]
struct Logger(Mutex<Vec<(LogLevel, String, Option<String>)>>);

impl LoggerInterface for Logger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        let key = context.iter().find_map(|(name, value)| match value {
            ContextValue::Value(key) if name == "key" => {
                key.to_php_string().map(|key| key.to_string())
            }
            _ => None,
        });
        self.0
            .lock()
            .unwrap()
            .push((level, message.to_owned(), key));
    }
}

#[test]
fn testGetElectsHitForEarlyExpiration() {
    let logger = Arc::new(Logger::default());
    let pool = create_pool("testGetElectsHitForEarlyExpiration");
    pool.set_logger(logger.clone());
    save_wrapped(
        &pool,
        "stale",
        php2rs_compatibility_tools::value::clock::time() + 1000,
        &[],
    );

    let mut metadata = PhpArray::new();
    let got = pool
        .get(
            b"foo",
            &mut |_, _| {
                panic!("Callback should not be called when the item is far from its expiration")
            },
            None,
            &mut metadata,
        )
        .unwrap();
    assert_eq!(Value::from("stale"), got);
    assert!(logger.0.lock().unwrap().is_empty());

    let got = pool
        .get(
            b"foo",
            &mut |_, _| Ok(Value::from("fresh")),
            Some(f64::MAX),
            &mut metadata,
        )
        .unwrap();
    assert_eq!(Value::from("fresh"), got);
    let messages = logger.0.lock().unwrap().clone();
    assert_eq!(1, messages.len(), "{messages:?}");
    let (level, message, key) = &messages[0];
    assert!(matches!(level, LogLevel::Info));
    assert_eq!(
        (
            "Item \"{key}\" elected for early recomputation {delta}s before its expiration",
            Some("foo")
        ),
        (message.as_str(), key.as_deref())
    );
    assert_eq!(Value::from("fresh"), pool.get_item(b"foo").unwrap().get());
}

#[test]
fn testGetComputesAgainAfterCallbackThrew() {
    let pool = create_pool("testGetComputesAgainAfterCallbackThrew");

    let mut metadata = PhpArray::new();
    let error = pool
        .get(
            b"foo",
            &mut |_, _| Err(Exception::logic("boom")),
            None,
            &mut metadata,
        )
        .unwrap_err();
    assert_eq!("boom", Exception::of(&*error).unwrap().message);

    let got = pool
        .get(
            b"foo",
            &mut |_, _| Ok(Value::from("bar")),
            None,
            &mut metadata,
        )
        .unwrap();
    assert_eq!(Value::from("bar"), got);
    assert_eq!(Value::from("bar"), pool.get_item(b"foo").unwrap().get());
}
