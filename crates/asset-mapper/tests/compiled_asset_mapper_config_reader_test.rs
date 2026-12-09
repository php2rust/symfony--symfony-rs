//! Port of CompiledAssetMapperConfigReaderTest.php.
//!
//! The writable root is a temporary directory per test.
//!
//! Upstream: symfony/asset-mapper Tests/CompiledAssetMapperConfigReaderTest.php

use php_value::{PhpArray, Value, json};
use symfony_asset_mapper::{CompiledAssetMapperConfig, CompiledAssetMapperConfigReader};
use symfony_filesystem::Filesystem;
use symfony_finder::fs;

use crate::common::{ScratchDir, TestResult, touch};

fn foo_bar() -> Value {
    let mut array = PhpArray::new();
    array.insert("foo", Value::from("bar"));
    Value::Array(array)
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
