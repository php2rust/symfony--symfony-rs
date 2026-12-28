//! Port of Compressor/BrotliCompressorTest.php.
//!
//! Skipped, as upstream, when Brotli is unsupported (no `brotli` feature
//! and no `brotli` command). With the feature, the test also reads the
//! `.br` file back.
//!
//! Upstream: symfony/asset-mapper Tests/Compressor/BrotliCompressorTest.php

use php2rs_rustfony_asset_mapper::compressor::{
    BrotliCompressor, CompressorInterface, SupportedCompressorInterface,
};
use symfony_filesystem::Filesystem;

use crate::common::{ScratchDir, TestResult, exists};

#[test]
fn testCompress() -> TestResult {
    if BrotliCompressor::default()
        .get_unsupported_reason()
        .is_some()
    {
        // markTestSkipped($reason)
        return Ok(());
    }
    let root = ScratchDir::new("brotli-compress");
    let filesystem = Filesystem::new();
    filesystem.dump_file(&root.path("/foo/bar.js"), b"foobar")?;

    BrotliCompressor::default().compress(&root.path("/foo/bar.js"))?;

    assert!(exists(&root.path("/foo/bar.js.br")));
    #[cfg(feature = "brotli")]
    {
        let compressed = filesystem.read_file(&root.path("/foo/bar.js.br"))?;
        let mut decoded = Vec::new();
        brotli::BrotliDecompress(&mut compressed.as_slice(), &mut decoded)?;
        assert_eq!(decoded, b"foobar");
    }
    Ok(())
}
