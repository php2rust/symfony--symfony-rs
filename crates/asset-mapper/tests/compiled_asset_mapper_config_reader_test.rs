//! Port of CompiledAssetMapperConfigReaderTest.php.
//!
//! The writable root is a temporary directory per test; the mocked clock
//! of the time-sensitive test is `php2rs_compatibility_tools::value::clock::mock()`.
//!
//! Upstream: symfony/asset-mapper Tests/CompiledAssetMapperConfigReaderTest.php

use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use php2rs_compatibility_tools::value::{PhpArray, Value, json};
use php2rs_rustfony_asset_mapper::{
    Class, CompiledAssetMapperConfig, CompiledAssetMapperConfigReader,
};
use rstest::rstest;
use symfony_cache::ArrayAdapter;
use symfony_filesystem::Filesystem;
use symfony_finder::fs;

use crate::common::{ScratchDir, TestResult, os, touch};

/// `['foo' => $value]`.
fn foo(value: &str) -> Value {
    let mut array = PhpArray::new();
    array.insert("foo", Value::from(value));
    Value::Array(array)
}

fn foo_bar() -> Value {
    foo("bar")
}

/// `new ArrayAdapter(0, false)`.
fn array_adapter() -> ArrayAdapter {
    ArrayAdapter::with_options(0, false, 0.0, 0, None)
        .unwrap_or_else(|_| panic!("the options are valid"))
}

/// `array_values($cache->getValues())`.
fn cached_values(cache: &ArrayAdapter) -> Vec<Value> {
    cache
        .get_values(false)
        .into_iter()
        .filter_map(|(_, value)| match value {
            symfony_cache::array_adapter::StoredValue::Plain(value) => Some(value),
            _ => None,
        })
        .collect()
}

/// `touch($path, $time)`.
fn touch_at(path: &[u8], time: i64) -> TestResult {
    let time = UNIX_EPOCH + Duration::from_secs(u64::try_from(time)?);
    std::fs::File::options()
        .write(true)
        .open(os(path))?
        .set_modified(time)?;
    Ok(())
}

fn cached_reader(root: &ScratchDir, cache: &ArrayAdapter) -> CompiledAssetMapperConfigReader {
    CompiledAssetMapperConfigReader::new(root.0.clone()).with_cache(Some(Arc::new(cache.clone())))
}

#[test]
fn testConfigExists() {
    let root = ScratchDir::new("camcr-exists");
    let reader = CompiledAssetMapperConfigReader::new(root.0.clone());
    assert!(!reader.config_exists(b"foo.json"));
    touch(&root.path("/foo.json"));
    assert!(reader.config_exists(b"foo.json"));
}

#[test]
fn testLoadConfig() -> TestResult {
    let root = ScratchDir::new("camcr-load");
    let reader = CompiledAssetMapperConfigReader::new(root.0.clone());
    Filesystem::new().dump_file(&root.path("/foo.json"), br#"{"foo": "bar"}"#)?;
    assert_eq!(reader.load_config(b"foo.json")?, foo_bar());
    Ok(())
}

#[test]
fn testConfigExistsIsIgnoredInDebugMode() {
    let root = ScratchDir::new("camcr-debug");
    touch(&root.path("/foo.json"));

    let prod_reader = CompiledAssetMapperConfigReader::new(root.0.clone()).with_debug(false);
    assert!(prod_reader.config_exists(b"foo.json"));

    // in debug, compiled config must be ignored so dev computes assets dynamically
    let debug_reader = CompiledAssetMapperConfigReader::new(root.0.clone()).with_debug(true);
    assert!(!debug_reader.config_exists(b"foo.json"));
}

#[test]
fn testLoadConfigKeepsTheDecodedDataInTheCache() -> TestResult {
    let root = ScratchDir::new("camcr-cache");
    let cache = array_adapter();
    let reader = cached_reader(&root, &cache);
    let mtime = php2rs_compatibility_tools::value::clock::time() - 10;
    reader.save_config(b"foo.json", &foo_bar())?;
    touch_at(&root.path("/foo.json"), mtime)?;

    assert_eq!(foo_bar(), reader.load_config(b"foo.json")?);
    assert_eq!(vec![foo_bar()], cached_values(&cache));

    // same size and same modification time: the file is not read again
    reader.save_config(b"foo.json", &foo("baz"))?;
    touch_at(&root.path("/foo.json"), mtime)?;

    assert_eq!(foo_bar(), reader.load_config(b"foo.json")?);
    Ok(())
}

#[rstest]
#[case("baz", 1)]
#[case("bazz", 0)]
fn testLoadConfigReadsTheFileAgainWhenItChanges(
    #[case] new_value: &str,
    #[case] mtime_shift: i64,
) -> TestResult {
    let root = ScratchDir::new("camcr-changes");
    let reader = cached_reader(&root, &array_adapter());
    let mtime = php2rs_compatibility_tools::value::clock::time() - 10;
    reader.save_config(b"foo.json", &foo_bar())?;
    touch_at(&root.path("/foo.json"), mtime)?;
    assert_eq!(foo_bar(), reader.load_config(b"foo.json")?);

    reader.save_config(b"foo.json", &foo(new_value))?;
    touch_at(&root.path("/foo.json"), mtime + mtime_shift)?;

    assert_eq!(foo(new_value), reader.load_config(b"foo.json")?);
    Ok(())
}

#[test]
fn testLoadConfigDoesNotCacheAFileWrittenDuringTheCurrentSecond() -> TestResult {
    let now = php2rs_compatibility_tools::value::clock::time();
    let clock = php2rs_compatibility_tools::value::clock::mock(now);
    let root = ScratchDir::new("camcr-current-second");
    let cache = array_adapter();
    let reader = cached_reader(&root, &cache);

    // compiling twice within a second gives the same modification time, and here the same size
    for value in ["bar", "baz"] {
        reader.save_config(b"foo.json", &foo(value))?;
        touch_at(&root.path("/foo.json"), now)?;
        assert_eq!(foo(value), reader.load_config(b"foo.json")?);
    }
    assert_eq!(Vec::<Value>::new(), cached_values(&cache));

    drop(clock);
    let _clock = php2rs_compatibility_tools::value::clock::mock(now + 1);
    let reader = cached_reader(&root, &cache);

    assert_eq!(foo("baz"), reader.load_config(b"foo.json")?);
    assert_eq!(vec![foo("baz")], cached_values(&cache));
    Ok(())
}

#[test]
fn testLoadConfigFailsOnARemovedFileEvenWhenCached() -> TestResult {
    let root = ScratchDir::new("camcr-removed");
    let reader = cached_reader(&root, &array_adapter());
    reader.save_config(b"foo.json", &foo_bar())?;
    touch_at(
        &root.path("/foo.json"),
        php2rs_compatibility_tools::value::clock::time() - 10,
    )?;
    assert_eq!(foo_bar(), reader.load_config(b"foo.json")?);

    reader.remove_config(b"foo.json")?;

    assert!(!reader.config_exists(b"foo.json"));
    let error = reader.load_config(b"foo.json").err();
    assert_eq!(
        Some(Class::Filesystem(symfony_filesystem::Class::Io)),
        error.map(|e| e.class())
    );
    Ok(())
}

#[test]
fn testLoadedConfigIsKeptInMemory() -> TestResult {
    let root = ScratchDir::new("camcr-memory");
    let reader = CompiledAssetMapperConfigReader::new(root.0.clone());
    Filesystem::new().dump_file(&root.path("/foo.json"), br#"{"foo": "bar"}"#)?;
    assert_eq!(foo_bar(), reader.load_config(b"foo.json")?);

    Filesystem::new().remove(&[&root.path("/foo.json")])?;

    assert!(reader.config_exists(b"foo.json"));
    assert_eq!(foo_bar(), reader.load_config(b"foo.json")?);
    Ok(())
}

#[test]
fn testSaveConfigForgetsTheLoadedConfig() -> TestResult {
    let root = ScratchDir::new("camcr-forget");
    let reader = CompiledAssetMapperConfigReader::new(root.0.clone());
    reader.save_config(b"foo.json", &foo_bar())?;
    assert_eq!(foo_bar(), reader.load_config(b"foo.json")?);

    reader.save_config(b"foo.json", &foo("baz"))?;

    assert_eq!(foo("baz"), reader.load_config(b"foo.json")?);
    Ok(())
}

#[test]
fn testSaveConfig() -> TestResult {
    let root = ScratchDir::new("camcr-save");
    let reader = CompiledAssetMapperConfigReader::new(root.0.clone());
    let saved = reader.save_config(b"foo.json", &foo_bar())?;
    assert_eq!(fs::realpath(&saved), Some(root.path("/foo.json")));
    let content = Filesystem::new().read_file(&root.path("/foo.json"))?;
    assert_eq!(
        json::decode_assoc(&content, 512, false).ok(),
        Some(foo_bar())
    );
    Ok(())
}

#[test]
fn testRemoveConfig() -> TestResult {
    let root = ScratchDir::new("camcr-remove");
    let reader = CompiledAssetMapperConfigReader::new(root.0.clone());
    touch(&root.path("/foo.json"));
    assert!(reader.config_exists(b"foo.json"));
    reader.remove_config(b"foo.json")?;
    assert!(!reader.config_exists(b"foo.json"));
    Ok(())
}
