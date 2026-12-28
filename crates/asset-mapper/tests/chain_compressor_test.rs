//! Port of Compressor/ChainCompressorTest.php.
//!
//! Upstream: symfony/asset-mapper Tests/Compressor/ChainCompressorTest.php

use php2rs_rustfony_asset_mapper::compressor::{
    BrotliCompressor, ChainCompressor, CompressorInterface, GzipCompressor,
    SupportedCompressorInterface, ZstandardCompressor,
};
use symfony_filesystem::Filesystem;

use crate::common::{ScratchDir, TestResult, exists};

#[test]
fn testCompress() -> TestResult {
    let mut extensions = Vec::new();
    if GzipCompressor::default().get_unsupported_reason().is_none() {
        extensions.push("gz");
    }
    if BrotliCompressor::default()
        .get_unsupported_reason()
        .is_none()
    {
        extensions.push("br");
    }
    if ZstandardCompressor::default()
        .get_unsupported_reason()
        .is_none()
    {
        extensions.push("zst");
    }
    if extensions.is_empty() {
        // markTestSkipped: No supported compressors available.
        return Ok(());
    }

    let root = ScratchDir::new("chain-compress");
    Filesystem::new().dump_file(&root.path("/foo/bar.js"), b"foobar")?;
    ChainCompressor::default().compress(&root.path("/foo/bar.js"))?;

    for extension in extensions {
        assert!(
            exists(&root.path(&format!("/foo/bar.js.{extension}"))),
            "{extension}"
        );
    }
    Ok(())
}
