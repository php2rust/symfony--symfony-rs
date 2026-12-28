//! Port of `FlysystemKeyLoaderTest`.
//!
//! Upstream: symfony/flysystem-key-management Tests/FlysystemKeyLoaderTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::serialize::try_serialize;
use php2rs_compatibility_tools::value::{PhpObject as _, Thrown, Value};
use php2rs_rustfony_flysystem_key_management::{FilesystemReader, FlysystemKeyLoader, ReadError};
use rstest::rstest;
use symfony_key_management::exception::{INVALID_ARGUMENT, KEY_NOT_FOUND, LOGIC, RUNTIME};
use symfony_key_management::key_loader::KeyLoaderInterface as _;
use symfony_service_contracts::ResetInterface as _;

use crate::support::{assert_throws, reader};

const SECRET: &[u8] = b"S3CR3T-KEY-MATERIAL-0123456789ab";

fn build_reader(files: &[(&'static str, &[u8])]) -> Arc<dyn FilesystemReader> {
    let files: Vec<_> = files
        .iter()
        .map(|(name, key)| (*name, key.to_vec()))
        .collect();
    reader(move |location| {
        let file = files.iter().find(|(name, _)| name.as_bytes() == location);
        file.map(|(_, key)| key.clone())
            .ok_or_else(|| ReadError::from_location(location, b""))
    })
}

fn loader(reader: Arc<dyn FilesystemReader>) -> FlysystemKeyLoader {
    FlysystemKeyLoader::new(reader, "", "")
}

/// The mock that expects `read('app')` once for each of the answers.
struct Mock {
    loader: FlysystemKeyLoader,
    calls: Arc<AtomicUsize>,
    expected: usize,
}

impl Mock {
    fn new(answers: Vec<Option<[u8; 32]>>) -> Self {
        let calls = Arc::new(AtomicUsize::new(0));
        let expected = answers.len();
        let counter = Arc::clone(&calls);
        let reader = reader(move |location| {
            assert_eq!(location, b"app");
            let answer = answers[counter.fetch_add(1, Ordering::Relaxed)];
            answer
                .map(Vec::from)
                .ok_or_else(|| ReadError::from_location(location, b""))
        });
        Self {
            loader: loader(reader),
            calls,
            expected,
        }
    }

    fn verify(&self) {
        assert_eq!(self.calls.load(Ordering::Relaxed), self.expected);
    }
}

#[track_caller]
fn assert_loads(key: &[u8], loader: &FlysystemKeyLoader, key_id: &str) {
    assert_eq!(**loader.load(key_id.as_bytes()).unwrap(), *key);
}

const FIRST: [u8; 32] = [0xaa; 32];
const SECOND: [u8; 32] = [0xbb; 32];

#[test]
fn testReadsKeyFromFlysystem() {
    assert_loads(&FIRST, &loader(build_reader(&[("app", &FIRST)])), "app");
}

#[test]
fn testLoadedKeysAreMemoized() {
    let mock = Mock::new(vec![Some(FIRST)]);
    assert_loads(&FIRST, &mock.loader, "app");
    assert_loads(&FIRST, &mock.loader, "app");
    mock.verify();
}

#[test]
fn testResetClearsLoadedKeys() {
    let mock = Mock::new(vec![Some(FIRST), Some(SECOND)]);
    assert_loads(&FIRST, &mock.loader, "app");
    mock.loader.reset();
    assert_loads(&SECOND, &mock.loader, "app");
    assert_loads(&SECOND, &mock.loader, "app");
    mock.verify();
}

#[test]
fn testClonesHaveIndependentCaches() {
    let mock = Mock::new(vec![Some(FIRST), Some(SECOND)]);
    assert_loads(&FIRST, &mock.loader, "app");

    let clone = mock.loader.clone();
    assert_loads(&SECOND, &clone, "app");
    assert_loads(&FIRST, &mock.loader, "app");
    assert_loads(&SECOND, &clone, "app");
    mock.verify();
}

#[test]
fn testFailedReadsAreNotMemoized() {
    let mock = Mock::new(vec![None, Some(FIRST)]);
    assert_throws(KEY_NOT_FOUND, "", mock.loader.load(b"app"));
    assert_loads(&FIRST, &mock.loader, "app");
    mock.verify();
}

#[test]
fn testDirectoryAndExtensionAreCombined() {
    let reader = build_reader(&[("secrets/app.bin", &SECOND)]);
    let loader = FlysystemKeyLoader::new(reader, "secrets", ".bin");
    assert_loads(&SECOND, &loader, "app");
}

#[test]
fn testMissingKeySurfacesAsKeyNotFound() {
    let loader = loader(build_reader(&[]));
    assert_throws(KEY_NOT_FOUND, "", loader.load(b"absent"));
}

#[test]
fn testGenericFlysystemErrorsBecomeRuntimeException() {
    let loader = loader(reader(|_| {
        let e = Thrown::new("RuntimeException@anonymous", "", 0);
        Err(ReadError::Filesystem(e))
    }));
    assert_throws(
        RUNTIME,
        "Failed to read key material for \"app\"",
        loader.load(b"app"),
    );
}

#[rstest]
#[case::parent_traversal("../etc/passwd")]
#[case::embedded_parent_traversal("tenant-a/../../etc/passwd")]
#[case::leading_dot_segment("./app")]
#[case::empty_segment("tenant-a//master")]
#[case::null_byte("app\0.key")]
#[case::backslash_parent_traversal("..\\..\\secret.txt")]
#[case::backslash_parent_segment("..\\app.bin")]
#[case::backslash_separator("a\\b")]
fn testRejectsMaliciousKeyIds(#[case] key_id: &str) {
    let loader = loader(build_reader(&[]));
    assert_throws(INVALID_ARGUMENT, "", loader.load(key_id.as_bytes()));
}

#[test]
fn testKeyMaterialIsReturnedVerbatim() {
    let key = [0xcc; 32];
    let files = [
        ("raw", key.to_vec()),
        ("lf", [&key[..], b"\n"].concat()),
        ("crlf", [&key[..], b"\r\n"].concat()),
    ];
    let loader = loader(build_reader(
        &files.each_ref().map(|(name, key)| (*name, &key[..])),
    ));
    for (name, key) in &files {
        assert_loads(key, &loader, name);
    }
}

#[test]
fn testCachedKeyMaterialIsNotExposedByPrintingTools() {
    let loader = loader(build_reader(&[("app", SECRET)]));
    assert_loads(SECRET, &loader, "app");

    let secret = String::from_utf8_lossy(SECRET);
    assert!(!format!("{loader:?}{loader:#?}").contains(&*secret));
    // What var_dump(), print_r() and var_export() read of an object.
    assert!(!format!("{:?}", loader.properties()).contains(&*secret));
}

#[test]
fn testSerializingAfterCachingKeyMaterialIsRefused() {
    let loader = loader(build_reader(&[("app", SECRET)]));
    loader.load(b"app").unwrap();

    assert_throws(
        LOGIC,
        "cannot be serialized",
        try_serialize(&Value::new_object(loader)),
    );
}
