//! `PhpFilesAdapter`'s files and its metadata wrapper against PHP 8.4.27's
//! answers recorded by `oracle/recorders/cache_php_files_adapter.php`
//! (`scripts/record.sh cache-php-files-adapter`): the files that saving
//! items with no expiry writes (their paths, from `getFile()`'s hash, and
//! their code), in both modes, and `VarExporter::export()` and
//! `__unserialize()` of the `ValueWrapper`.
//!
//! Upstream: none

use std::path::{Path, PathBuf};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::{Classes, serialize, unserialize};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::PhpFilesAdapter;
use php2rs_rustfony_cache::value_wrapper::ValueWrapper;
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use serde_json::Value as Json;

fn data() -> Json {
    serde_json::from_str(include_str!("data/php_files_adapter.json")).unwrap()
}

fn decoded(json: &Json) -> Vec<u8> {
    php2rs_compatibility_tools::value::base64::decode(json.as_str().unwrap().as_bytes())
}

fn unserialized(json: &Json) -> Value {
    unserialize(&decoded(json), &Classes::new(), &Registry::default()).unwrap()
}

/// The files under `root`, by path from it, sorted.
fn files(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(root, &path, out);
        } else {
            let name = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace(std::path::MAIN_SEPARATOR, "/");
            out.push((name, std::fs::read(&path).unwrap()));
        }
    }
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "symfony-rs-php-files-recorded-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn saving_writes_the_files_php_writes() {
    let data = data();
    let items = data["items"].as_array().unwrap();
    assert_eq!(items.len(), 19);
    for (mode, append_only) in [("default", false), ("append_only", true)] {
        let dir = scratch(mode);
        {
            let dir_bytes = php2rs_compatibility_tools::value::path::from_path(&dir);
            let cache =
                PhpFilesAdapter::create(b"sf-cache", 0, Some(&dir_bytes), append_only).unwrap();
            for item in items {
                let key = decoded(&item["key"]);
                let mut cache_item = cache.get_item(&key).unwrap();
                cache_item.set(unserialized(&item["value"]));
                assert!(cache.save(&cache_item), "{}", String::from_utf8_lossy(&key));
            }
        }
        let root = dir.join("sf-cache");
        let mut written = Vec::new();
        files(&root, &root, &mut written);
        written.sort();
        let expected: Vec<(String, Vec<u8>)> = data["files"][mode]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| {
                (
                    f["path"].as_str().unwrap().to_owned(),
                    decoded(&f["content"]),
                )
            })
            .collect();
        assert_eq!(written.len(), expected.len(), "{mode}");
        for ((path, content), (expected_path, expected_content)) in written.iter().zip(&expected) {
            assert_eq!(path, expected_path, "{mode}");
            assert_eq!(
                String::from_utf8_lossy(content),
                String::from_utf8_lossy(expected_content),
                "{mode} {path}"
            );
            assert_eq!(content, expected_content, "{mode} {path}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn the_wrapper_exports_and_unserializes_as_php() {
    let data = data();
    let wrappers = data["wrappers"].as_array().unwrap();
    assert_eq!(wrappers.len(), 9);
    for case in wrappers {
        let Value::Array(metadata) = unserialized(&case["metadata"]) else {
            panic!("metadata is an array");
        };
        let wrapper = ValueWrapper::new(unserialized(&case["value"]), metadata);
        let code = wrapper.export().unwrap();
        assert_eq!(
            String::from_utf8_lossy(&code),
            String::from_utf8_lossy(&decoded(&case["code"]))
        );
        assert_eq!(code, decoded(&case["code"]));

        let back = ValueWrapper::unserialize(&wrapper.serialize()).unwrap();
        assert_eq!(back.value, wrapper.value);
        assert_eq!(
            serialize(&Value::Array(back.metadata)).as_bytes(),
            decoded(&case["unserialized"])
        );
    }
}

/// A wrapper read back from the file a save wrote: `getItem()` gives the
/// value and its metadata.
#[test]
fn a_wrapped_value_is_read_back_with_its_metadata() {
    for append_only in [false, true] {
        let dir = scratch(if append_only { "wrapped-ao" } else { "wrapped" });
        let dir_bytes = php2rs_compatibility_tools::value::path::from_path(&dir);
        let mut metadata = PhpArray::new();
        let cache = PhpFilesAdapter::create(b"", 0, Some(&dir_bytes), append_only).unwrap();
        let value = symfony_cache_contracts::CacheInterface::get(
            &cache,
            b"foo",
            &mut |item, _| {
                item.expires_after(Some(psr_cache::Ttl::Seconds(100)));
                Ok(Value::from("bar"))
            },
            None,
            &mut metadata,
        )
        .unwrap();
        assert_eq!(value, Value::from("bar"));
        let reader = PhpFilesAdapter::create(b"", 0, Some(&dir_bytes), append_only).unwrap();
        let item = reader.get_item(b"foo").unwrap();
        assert!(item.is_hit());
        assert_eq!(item.get(), Value::from("bar"));
        let read = symfony_cache_contracts::ItemInterface::get_metadata(&item);
        assert!(
            read.get(&php2rs_compatibility_tools::value::Key::from("expiry"))
                .is_some(),
            "{read:?}"
        );
        assert!(
            read.get(&php2rs_compatibility_tools::value::Key::from("ctime"))
                .is_some(),
            "{read:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
