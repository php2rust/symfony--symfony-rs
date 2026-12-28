//! Port of Path/LocalPublicAssetsFilesystemTest.php.
//!
//! The writable root is a temporary directory per test (upstream uses one
//! fixture directory and runs the tests one by one).
//!
//! Upstream: symfony/asset-mapper Tests/Path/LocalPublicAssetsFilesystemTest.php

use std::io::Read;
use std::sync::Arc;

use php2rs_rustfony_asset_mapper::compressor::GzipCompressor;
use php2rs_rustfony_asset_mapper::path::{
    LocalPublicAssetsFilesystem, PublicAssetsFilesystemInterface,
};
use symfony_filesystem::Filesystem;

use crate::common::{ScratchDir, TestResult, exists, fixture};

#[test]
fn testWrite() -> TestResult {
    let root = ScratchDir::new("lpaf-write");
    let filesystem = LocalPublicAssetsFilesystem::new(root.0.clone());
    filesystem.write(b"foo/bar.js", b"foobar")?;
    assert!(exists(&root.path("/foo/bar.js")));
    assert_eq!(
        Filesystem::new().read_file(&root.path("/foo/bar.js"))?,
        b"foobar"
    );

    // with a directory
    filesystem.write(b"foo/baz/bar.js", b"foobar")?;
    assert!(exists(&root.path("/foo/baz/bar.js")));
    Ok(())
}

#[test]
fn testCopy() -> TestResult {
    let root = ScratchDir::new("lpaf-copy");
    let filesystem = LocalPublicAssetsFilesystem::new(root.0.clone());
    filesystem.copy(&fixture("/importmaps/assets/pizza/index.js"), b"foo/bar.js")?;
    assert!(exists(&root.path("/foo/bar.js")));
    let content = Filesystem::new().read_file(&root.path("/foo/bar.js"))?;
    assert_eq!(content.trim_ascii(), b"console.log('pizza/index.js');");
    Ok(())
}

#[test]
fn testCompress() -> TestResult {
    let root = ScratchDir::new("lpaf-compress");
    let filesystem = LocalPublicAssetsFilesystem::with_compressor(
        root.0.clone(),
        Some(Arc::new(GzipCompressor::default())),
        vec![b"js".to_vec()],
    );
    filesystem.write(b"foo/baz/bar.js", b"foobar")?;

    assert!(exists(&root.path("/foo/baz/bar.js")));
    assert_eq!(
        Filesystem::new().read_file(&root.path("/foo/baz/bar.js"))?,
        b"foobar"
    );

    assert!(exists(&root.path("/foo/baz/bar.js.gz")));
    let compressed = Filesystem::new().read_file(&root.path("/foo/baz/bar.js.gz"))?;
    let mut decoded = Vec::new();
    flate2::read::GzDecoder::new(compressed.as_slice()).read_to_end(&mut decoded)?;
    assert_eq!(decoded, b"foobar");

    filesystem.write(b"foo/baz/bar.css", b"foobar")?;
    assert!(exists(&root.path("/foo/baz/bar.css")));
    assert!(!exists(&root.path("/foo/baz/bar.css.gz")));
    Ok(())
}
