//! AbstractAdapterCreateSystemCacheTest.php at symfony/cache. `APCu` is never
//! put in front of the files here, so the tests with a directory that is
//! read-only or without `OPcache` are `n/a`, and
//! `testReturnedAdapterKeepsItemsAcrossInstances` runs its `writable` case.
//!
//! Upstream: symfony/cache Tests/Adapter/AbstractAdapterCreateSystemCacheTest.php

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_cache::{AbstractAdapter, AdapterInterface, PhpFilesAdapter};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use symfony_cache_contracts::CacheInterface;

/// `$this->directory`, removed on drop.
struct Directory(PathBuf);

impl Directory {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        Self(std::env::temp_dir().join(format!(
            "symfony-system-cache-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        )))
    }

    /// `AbstractAdapter::createSystemCache('ns', 0, $this->version,
    /// $this->directory)`.
    fn create_system_cache(&self) -> PhpFilesAdapter {
        let directory = php2rs_compatibility_tools::value::path::from_path(&self.0);
        AbstractAdapter::create_system_cache(b"ns", 0, b"version", &directory, None).unwrap()
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const PHP_FILES_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\PhpFilesAdapter";

#[test]
fn testWritableDirectoryWithOpcacheUsesPhpFilesAdapterAlone() {
    let directory = Directory::new();

    assert_eq!(
        PHP_FILES_ADAPTER,
        directory.create_system_cache().debug_type()
    );
}

#[test]
fn testWithoutApcuUsesPhpFilesAdapterAlone() {
    let directory = Directory::new();

    assert_eq!(
        PHP_FILES_ADAPTER,
        directory.create_system_cache().debug_type()
    );
}

/// `$pool->get($key, static fn () => $value)`.
fn get(pool: &PhpFilesAdapter, key: &[u8], value: &Value) -> Value {
    let mut metadata = PhpArray::new();
    pool.get(key, &mut |_, _| Ok(value.clone()), None, &mut metadata)
        .unwrap()
}

/// `new \stdClass()` with a `foo`.
fn object(value: &str) -> Value {
    StdClass::object(php_array!["foo" => value])
}

#[test]
fn testReturnedAdapterKeepsItemsAcrossInstances() {
    let directory = Directory::new();

    let pool = directory.create_system_cache();
    let expected = object("bar");
    assert!(loose_equals(&expected, &get(&pool, b"object", &expected)));
    let mut item = pool.get_item(b"array").unwrap();
    assert!(!item.is_hit());
    item.set(Value::Array(php_array![1, 2, 3]));
    pool.save(&item);

    let pool = directory.create_system_cache();
    let fetched = get(&pool, b"object", &Value::Null);
    assert!(loose_equals(&expected, &fetched));
    assert!(!expected.identical(&fetched));
    fetched
        .as_object()
        .unwrap()
        .property_store()
        .unwrap()
        .set("foo", Value::from("baz"));
    assert!(loose_equals(
        &expected,
        &get(&pool, b"object", &Value::Null)
    ));
    assert!(pool.has_item(b"array").unwrap());
    assert_eq!(
        Value::Array(php_array![1, 2, 3]),
        pool.get_item(b"array").unwrap().get()
    );
    assert!(pool.delete_item(b"array").unwrap());
    assert!(!pool.get_item(b"array").unwrap().is_hit());

    let pool = directory.create_system_cache();
    assert!(!pool.has_item(b"array").unwrap());
    assert!(pool.has_item(b"object").unwrap());
}
