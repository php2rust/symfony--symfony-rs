//! Port of symfony/json-streamer Tests/StreamerDumperTest.php.
//!
//! Each test dumps into a directory of its own (upstream's tests share
//! one and run one at a time).
//!
//! Upstream: symfony/json-streamer Tests/StreamerDumperTest.php

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use symfony_json_streamer::mapping::PropertyMetadataLoader;
use symfony_json_streamer::streamer_dumper::StreamerDumper;
use symfony_type_info::Type;
use symfony_type_info::type_resolver::TypeResolver;

/// `sys_get_temp_dir().'/symfony_json_streamer_test/any'`, one per test,
/// emptied.
fn cache_dir(case: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join("symfony_json_streamer_test")
        .join("streamer_dumper")
        .join(case);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// `$this->createStub(PropertyMetadataLoaderInterface::class)`: no
/// method is called on it.
fn dumper(dir: &std::path::Path) -> StreamerDumper {
    StreamerDumper::new(
        Arc::new(PropertyMetadataLoader::new(Arc::new(TypeResolver::create(
            None,
        )))),
        dir.to_string_lossy().as_bytes(),
    )
}

fn bytes(path: &std::path::Path) -> Vec<u8> {
    path.to_string_lossy().as_bytes().to_vec()
}

#[cfg(feature = "config")]
#[test]
fn testDumpWithConfigCache() {
    let dir = cache_dir("config_cache");
    let path = dir.join("streamer.php");
    let dumper = dumper(&dir).with_cache_factory(Some(Arc::new(
        symfony_config::ConfigCacheFactory::new(true),
    )));
    dumper
        .dump(&Type::int(), &bytes(&path), || Ok("CONTENT".to_owned()))
        .unwrap();
    assert!(path.exists());
    assert!(dir.join("streamer.php.meta").exists());
    assert!(dir.join("streamer.php.meta.json").exists());
    assert_eq!("CONTENT", std::fs::read_to_string(&path).unwrap());
}

#[test]
fn testDumpWithoutConfigCache() {
    let dir = cache_dir("without_config_cache");
    let path = dir.join("streamer.php");
    dumper(&dir)
        .dump(&Type::int(), &bytes(&path), || Ok("CONTENT".to_owned()))
        .unwrap();
    assert!(path.exists());
    assert_eq!("CONTENT", std::fs::read_to_string(&path).unwrap());
}

#[test]
fn testDumpDoesNotOverwriteExistingFile() {
    let dir = cache_dir("does_not_overwrite");
    let path = dir.join("streamer.php");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&path, "EXISTING").unwrap();
    let generated = Mutex::new(false);
    dumper(&dir)
        .dump(&Type::int(), &bytes(&path), || {
            *generated.lock().unwrap() = true;
            Ok("CONTENT".to_owned())
        })
        .unwrap();
    assert!(!*generated.lock().unwrap());
    assert_eq!("EXISTING", std::fs::read_to_string(&path).unwrap());
}
