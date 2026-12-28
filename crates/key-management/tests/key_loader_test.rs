//! The key loaders.
//!
//! Upstream: symfony/key-management Tests/KeyLoader/FilesystemKeyLoaderTest.php Tests/KeyLoader/InMemoryKeyLoaderTest.php

use php2rs_rustfony_key_management::exception::{INVALID_ARGUMENT, KEY_NOT_FOUND};
use php2rs_rustfony_key_management::key_loader::{
    FilesystemKeyLoader, InMemoryKeyLoader, KeyLoaderInterface as _,
};
use rstest::rstest;

use crate::support::{TempDir, assert_throws};

fn loader(dir: &TempDir, extension: &str) -> FilesystemKeyLoader {
    FilesystemKeyLoader::new(&dir.bytes(), extension).unwrap()
}

#[test]
fn testReadsKeyFromFile() {
    let dir = TempDir::new("fs-loader");
    dir.write("app", &[0xaa; 32]);
    assert_eq!(vec![0xaa; 32], *loader(&dir, "").load(b"app").unwrap());
}

#[test]
fn testReadsKeyWithExtension() {
    let dir = TempDir::new("fs-loader");
    dir.write("app.key", &[0xbb; 32]);
    assert_eq!(vec![0xbb; 32], *loader(&dir, ".key").load(b"app").unwrap());
}

#[test]
fn testSubdirectoriesAreAllowed() {
    let dir = TempDir::new("fs-loader");
    std::fs::create_dir(dir.path().join("tenant-a")).unwrap();
    dir.write("tenant-a/master", &[0xcc; 32]);
    assert_eq!(
        vec![0xcc; 32],
        *loader(&dir, "").load(b"tenant-a/master").unwrap()
    );
}

#[test]
fn testMissingFileThrowsKeyNotFound() {
    let dir = TempDir::new("fs-loader");
    assert_throws(KEY_NOT_FOUND, loader(&dir, "").load(b"absent"));
}

#[rstest]
#[case::parent_traversal(b"../etc/passwd")]
#[case::embedded_parent_traversal(b"tenant-a/../../etc/passwd")]
#[case::null_byte(b"app\x00.key")]
fn testRejectsTraversalAttempts(#[case] key_id: &[u8]) {
    let dir = TempDir::new("fs-loader");
    assert_throws(INVALID_ARGUMENT, loader(&dir, "").load(key_id));
}

#[test]
fn testRedundantSegmentsAreNormalized() {
    let dir = TempDir::new("fs-loader");
    dir.write("app", &[0xdd; 32]);
    assert_eq!(vec![0xdd; 32], *loader(&dir, "").load(b"./app").unwrap());
}

#[test]
fn testFileContentIsReturnedVerbatim() {
    let dir = TempDir::new("fs-loader");
    let key = [0xee; 32];
    let lf = [&key[..], b"\n"].concat();
    let crlf = [&key[..], b"\r\n"].concat();
    dir.write("lf", &lf);
    dir.write("crlf", &crlf);
    dir.write("exact", &key);
    let loader = loader(&dir, "");
    assert_eq!(lf, *loader.load(b"lf").unwrap());
    assert_eq!(crlf, *loader.load(b"crlf").unwrap());
    assert_eq!(key.to_vec(), *loader.load(b"exact").unwrap());
}

#[test]
fn testReturnsExactBytes() {
    let loader = InMemoryKeyLoader::new([("app", vec![0xaa; 32])]);
    assert_eq!(vec![0xaa; 32], *loader.load(b"app").unwrap());
}

#[test]
fn testThrowsKeyNotFoundForUnknownKey() {
    let loader = InMemoryKeyLoader::new::<&str, Vec<u8>>([]);
    assert_throws(KEY_NOT_FOUND, loader.load(b"missing"));
}
