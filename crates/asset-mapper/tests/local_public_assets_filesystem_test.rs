//! Port of Path/LocalPublicAssetsFilesystemTest.php.
//!
//! The writable root is a temporary directory per test (upstream uses one
//! fixture directory and runs the tests one by one). testCompress waits
//! for the `GzipCompressor` port.
//!
//! Upstream: symfony/asset-mapper Tests/Path/LocalPublicAssetsFilesystemTest.php

use symfony_asset_mapper::path::{LocalPublicAssetsFilesystem, PublicAssetsFilesystemInterface};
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
