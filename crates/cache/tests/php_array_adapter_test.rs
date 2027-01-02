//! PhpArrayAdapterTest.php at symfony/cache
//! 385f37a95296a9d4bc0204c9c49ee4765d4fe989: the tests that need no
//! objects (`VarExporter` exports none here) and `testNotUnserializable`.
//! Names and assertions are PHPUnit's. `testGetMetadata`, `testClearPrefix` and
//! `testClearPrefixWithUnderscore` use a `FilesystemAdapter` fallback, as
//! upstream's `createCachePool()` does for them. `PhpArrayAdapterWrapper`
//! is the test's subclass whose `save()` warms the file up again with
//! every value saved so far.
//!
//! The files `warmUp()` writes, and the values read back, are checked
//! against PHP 8.4.27's (`tests/data/php_array_adapter.json`,
//! `oracle/recorders/cache_php_array_adapter.php`).
//!
//! Upstream: symfony/cache Tests/Adapter/PhpArrayAdapterTest.php

use std::path::PathBuf;
use std::sync::Mutex;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::{Classes, serialize, unserialize};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value, php_array};
use php2rs_rustfony_cache::exception::Exception;
use php2rs_rustfony_cache::{ArrayAdapter, CacheItem, NullAdapter, PhpArrayAdapter};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use symfony_var_exporter::php_file::{self, Returned};

/// `sys_get_temp_dir().'/symfony-cache'`, one per test (Rust runs tests in
/// parallel); `tearDown()` removes it.
struct TempDir(PathBuf);

impl TempDir {
    fn new(test: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("symfony-cache-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }

    /// `self::$file`.
    fn file(&self) -> String {
        self.0
            .join("php-array-adapter-test.php")
            .to_string_lossy()
            .into_owned()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `class PhpArrayAdapterWrapper extends PhpArrayAdapter`.
struct PhpArrayAdapterWrapper {
    adapter: PhpArrayAdapter<NullAdapter>,
    data: Mutex<PhpArray>,
}

impl PhpArrayAdapterWrapper {
    fn new(file: &str) -> Self {
        Self {
            adapter: PhpArrayAdapter::new(file, NullAdapter::new()),
            data: Mutex::new(PhpArray::new()),
        }
    }

    /// `save()`: `$this->data[$key] = $item->get()`, then
    /// `$this->warmUp($this->data)`. A value `warmUp()` cannot export
    /// throws there; here `save()` gives false for it.
    fn save(&self, item: &CacheItem) -> bool {
        let mut data = self.data.lock().unwrap();
        data.insert(Key::from_bytes(item.get_key()), item.get());
        self.adapter.warm_up(&data).is_ok()
    }

    fn get_item(&self, key: &[u8]) -> CacheItem {
        self.adapter.get_item(key).unwrap()
    }

    fn get_items(&self, keys: &[&[u8]]) -> Vec<CacheItem> {
        self.adapter.get_items(keys).unwrap()
    }
}

/// `createCachePool()` for the tests that use the wrapper.
fn create_cache_pool(dir: &TempDir) -> PhpArrayAdapterWrapper {
    PhpArrayAdapterWrapper::new(&dir.file())
}

fn eval_file(file: &str) -> Value {
    let source = std::fs::read(file).unwrap();
    match php_file::evaluate(&source).unwrap() {
        Returned::Value(value) => value,
        Returned::Nothing => panic!("no return"),
    }
}

#[test]
fn testStoredFile() {
    let dir = TempDir::new("testStoredFile");
    let data = php_array![
        "integer" => 42,
        "float" => 42.42,
        "boolean" => true,
        "array_simple" => php_array!["foo", "bar"],
        "array_associative" => php_array!["foo" => "bar", "foo2" => "bar2"],
    ];
    let expected = Value::Array(php_array![
        php_array![
            "integer" => 0,
            "float" => 1,
            "boolean" => 2,
            "array_simple" => 3,
            "array_associative" => 4,
        ],
        php_array![
            0 => 42,
            1 => 42.42,
            2 => true,
            3 => php_array!["foo", "bar"],
            4 => php_array!["foo" => "bar", "foo2" => "bar2"],
        ],
    ]);

    let adapter = create_cache_pool(&dir);
    adapter.adapter.warm_up(&data).unwrap();

    let values = eval_file(&dir.file());

    assert!(
        values.identical(&expected),
        "Warm up should create a PHP file that OPCache can load in memory"
    );
}

#[test]
fn testDeleteItemsOnUninitializedAdapter() {
    let dir = TempDir::new("testDeleteItemsOnUninitializedAdapter");
    // A stored (read-only) key must be handled the same way whether the
    // adapter has been initialized yet or not, and identically to deleteItem().
    PhpArrayAdapter::new(dir.file(), NullAdapter::new())
        .warm_up(&php_array!["foo" => "stored-value"])
        .unwrap();

    let fallback = ArrayAdapter::new();
    let mut item = fallback.get_item(b"foo").unwrap();
    item.set(Value::from("fallback-value"));
    fallback.save(&item);

    // Fresh, not-yet-initialized instance; deleteItems() is the first call.
    let adapter = PhpArrayAdapter::new(dir.file(), fallback);

    assert!(
        !adapter.delete_items(&[b"foo"]).unwrap(),
        "A stored key cannot be deleted."
    );
    assert!(
        adapter.pool().has_item(b"foo").unwrap(),
        "A stored key must not be deleted from the fallback pool."
    );
}

/// `NotUnserializable`: upstream exports it and its `__unserialize()`
/// throws when the value is read, so the item is a miss. This port's
/// `VarExporter` cannot export an object of this class, so `warmUp()`
/// refuses it ("non-serializable") and the item is a miss as well.
#[derive(Debug)]
struct NotUnserializable;

impl PhpObject for NotUnserializable {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Cache\\Tests\\Adapter\\NotUnserializable"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

#[test]
fn testNotUnserializable() {
    let dir = TempDir::new("testNotUnserializable");
    let cache = create_cache_pool(&dir);

    let mut item = cache.get_item(b"foo");
    item.set(Value::new_object(NotUnserializable));
    cache.save(&item);

    let item = cache.get_item(b"foo");
    assert!(!item.is_hit());

    let mut item = cache.get_items(&[b"foo"]).pop().unwrap();
    item.set(Value::new_object(NotUnserializable));
    cache.save(&item);

    let item = cache.get_items(&[b"foo"]).pop().unwrap();
    assert!(!item.is_hit());
}

#[test]
fn testNullByteInKey() {
    let dir = TempDir::new("testNullByteInKey");
    let cache = create_cache_pool(&dir);

    let mut item = cache.get_item(b"a\0b");
    item.set(Value::Int(123));
    cache.save(&item);

    assert!(cache.get_item(b"a\0b").get().identical(&Value::Int(123)));
}

#[test]
fn testNumericKeysWorkAfterMemoryLeakPrevention() {
    let dir = TempDir::new("testNumericKeysWorkAfterMemoryLeakPrevention");
    let cache = create_cache_pool(&dir);
    let mut item = cache.get_item(b"50");
    item.set(Value::from("value-50"));
    cache.save(&item);

    for i in 0..1001 {
        cache.get_item(i.to_string().as_bytes());
    }

    assert_eq!(cache.get_item(b"50").get(), Value::from("value-50"));
}

#[test]
fn testWeirdDataMatchingMetadataWrappedValues() {
    let dir = TempDir::new("testWeirdDataMatchingMetadataWrappedValues");
    let cache = create_cache_pool(&dir);
    assert!(cache.adapter.clear());

    let mut item = cache.get_item(b"foobar");

    // it should be an array containing only one element
    // with key having a strlen of 10.
    let weird_data_matching_medatata_wrapped_value = php_array![1_234_567_890 => php_array![1]];

    item.set(Value::Array(weird_data_matching_medatata_wrapped_value));
    cache.save(&item);

    assert!(cache.adapter.has_item(b"foobar").unwrap());
}

fn unserialized(data: &str) -> Value {
    unserialize(data.as_bytes(), &Classes::new(), &Registry::default()).unwrap()
}

#[test]
fn warm_up_writes_the_file_php_writes() {
    let json: serde_json::Value =
        serde_json::from_str(include_str!("data/php_array_adapter.json")).unwrap();
    let cases = json["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 7);
    for (i, case) in cases.iter().enumerate() {
        let dir = TempDir::new(&format!("recorded-{i}"));
        let Value::Array(values) = unserialized(case["values"].as_str().unwrap()) else {
            panic!("an array");
        };
        PhpArrayAdapter::new(dir.file(), NullAdapter::new())
            .warm_up(&values)
            .unwrap();
        let file = std::fs::read(dir.file()).unwrap();
        assert_eq!(
            String::from_utf8_lossy(&file),
            case["file"].as_str().unwrap(),
            "case {i}"
        );

        // a new adapter reads the file back
        let reader = PhpArrayAdapter::new(dir.file(), NullAdapter::new());
        for item in case["items"].as_array().unwrap() {
            let key = item["key"].as_str().unwrap();
            let got = reader.get_item(key.as_bytes()).unwrap();
            assert_eq!(got.is_hit(), item["hit"].as_bool().unwrap(), "{key}");
            assert_eq!(
                serialize(&got.get()).as_bytes(),
                item["value"].as_str().unwrap().as_bytes(),
                "case {i}, {key}"
            );
        }
    }
}

#[test]
fn xxh128_matches_php() {
    let json: serde_json::Value =
        serde_json::from_str(include_str!("data/php_array_adapter.json")).unwrap();
    for case in json["xxh128"].as_array().unwrap() {
        let string = case["string"].as_str().unwrap();
        let hash = twox_hash::XxHash3_128::oneshot(string.as_bytes());
        assert_eq!(
            format!("{hash:032x}"),
            case["hash"].as_str().unwrap(),
            "{string}"
        );
    }
}

#[test]
fn warm_up_refuses_a_directory_and_objects() {
    let dir = TempDir::new("refusals");
    std::fs::create_dir_all(dir.0.join("php-array-adapter-test.php")).unwrap();
    let adapter = PhpArrayAdapter::new(dir.file(), NullAdapter::new());
    let error = adapter.warm_up(&php_array!["foo" => "bar"]).unwrap_err();
    assert_eq!(
        error.to_string(),
        format!("Cache path exists and is not a file: \"{}\".", dir.file())
    );
    assert!(
        Exception::of(&*error)
            .is_some_and(|e| e.instance_of("Psr\\Cache\\InvalidArgumentException"))
    );

    let other = PhpArrayAdapter::new(format!("{}/other.php", dir.0.display()), NullAdapter::new());
    // an object of a class symfony-var-exporter cannot describe
    let object = Value::new_object(
        php2rs_compatibility_tools::value::object::GenericObject::new(
            "App\\Unknown",
            PhpArray::new(),
        ),
    );
    let error = other.warm_up(&php_array!["foo" => object]).unwrap_err();
    assert_eq!(
        error.to_string(),
        "Cache key \"foo\" has non-serializable \"App\\Unknown\" value."
    );
}

#[test]
fn unsupported_php_is_refused_with_its_location() {
    let dir = TempDir::new("unsupported");
    std::fs::create_dir_all(&dir.0).unwrap();
    std::fs::write(dir.file(), "<?php\n\nreturn [[\n'foo' => FOO,\n], []];\n").unwrap();
    let adapter = PhpArrayAdapter::new(dir.file(), NullAdapter::new());
    let error = adapter.get_item(b"foo").unwrap_err();
    assert_eq!(
        error.to_string(),
        format!(
            "Cannot read the cache file \"{}\" (line 4, column 10): unsupported PHP in a data file: only literals and arrays are supported.",
            dir.file()
        )
    );
}

#[test]
fn clear_removes_the_file() {
    let dir = TempDir::new("clear");
    let adapter = PhpArrayAdapter::new(dir.file(), ArrayAdapter::new());
    adapter.warm_up(&php_array!["foo" => "bar"]).unwrap();
    assert!(adapter.has_item(b"foo").unwrap());
    assert!(!adapter.save(&CacheItem::with_key(b"foo")));
    assert!(adapter.clear());
    assert!(!std::path::Path::new(&dir.file()).exists());
    assert!(!adapter.has_item(b"foo").unwrap());
    assert!(
        !PhpArrayAdapter::new(dir.file(), NullAdapter::new())
            .has_item(b"foo")
            .unwrap()
    );
}

/// `createCachePool()` for `testGetMetadata`, `testClearPrefix` and
/// `testClearPrefixWithUnderscore`: `new PhpArrayAdapter(self::$file, new
/// FilesystemAdapter())`.
struct FilesystemFallbackCase;

impl crate::adapter_test_case::Case for FilesystemFallbackCase {
    type Pool = PhpArrayAdapter<php2rs_rustfony_cache::FilesystemAdapter>;

    const LABEL: &'static str = "php-array";

    fn create(dir: &[u8], default_lifetime: i64) -> Self::Pool {
        let file = [dir, b"/php-array-adapter-test.php"].concat();
        let fallback = php2rs_rustfony_cache::FilesystemAdapter::create(
            b"",
            default_lifetime,
            Some(dir),
            None,
        )
        .unwrap();
        PhpArrayAdapter::new(file, fallback)
    }
}

#[test]
fn testGetMetadata() {
    crate::adapter_test_case::test_get_metadata::<FilesystemFallbackCase>();
}

#[test]
fn testClearPrefix() {
    crate::adapter_test_case::test_clear_prefix::<FilesystemFallbackCase>();
}

#[test]
fn testClearPrefixWithUnderscore() {
    crate::adapter_test_case::test_clear_prefix_with_underscore::<FilesystemFallbackCase>();
}

#[cfg(unix)]
#[test]
fn testFailedWarmUpPreservesThePreviousCache() {
    if !crate::adapter_test_case::with_limited_file_size(
        "php_array_adapter_test::testFailedWarmUpPreservesThePreviousCache",
    ) {
        return;
    }
    let dir = TempDir::new("testFailedWarmUpPreservesThePreviousCache");
    let adapter = PhpArrayAdapter::new(dir.file(), NullAdapter::new());
    adapter.warm_up(&php_array!["foo" => "old"]).unwrap();
    let previous = std::fs::read(dir.file()).unwrap();

    let error = adapter
        .warm_up(&php_array!["foo" => "a".repeat(131_072)])
        .expect_err("The incomplete write should have failed.");

    assert_eq!(
        php2rs_rustfony_cache::exception::Kind::Cache,
        Exception::of(&*error).unwrap().kind
    );
    assert_eq!(previous, std::fs::read(dir.file()).unwrap());
    let parent = std::path::PathBuf::from(dir.file());
    let files = std::fs::read_dir(parent.parent().unwrap()).unwrap();
    assert_eq!(1, files.count());
}
