//! Port of Compressor/ZstandardCompressorTest.php.
//!
//! Skipped, as upstream, when Zstandard is unsupported (no `zstd`
//! feature and no `zstd` command). With the feature, the test also reads
//! the `.zst` file back.
//!
//! Upstream: symfony/asset-mapper Tests/Compressor/ZstandardCompressorTest.php

use php2rs_rustfony_asset_mapper::compressor::{
    CompressorInterface, SupportedCompressorInterface, ZstandardCompressor,
};
use symfony_filesystem::Filesystem;

use crate::common::{ScratchDir, TestResult, exists};

#[test]
fn testCompress() -> TestResult {
    if ZstandardCompressor::default()
        .get_unsupported_reason()
        .is_some()
    {
        // markTestSkipped($reason)
        return Ok(());
    }
    let root = ScratchDir::new("zstandard-compress");
    let filesystem = Filesystem::new();
    filesystem.dump_file(&root.path("/foo/bar.js"), b"foobar")?;

    ZstandardCompressor::default().compress(&root.path("/foo/bar.js"))?;

    assert!(exists(&root.path("/foo/bar.js.zst")));
    #[cfg(feature = "zstd")]
    {
        let compressed = filesystem.read_file(&root.path("/foo/bar.js.zst"))?;
        assert_eq!(zstd::decode_all(compressed.as_slice())?, b"foobar");
    }
    Ok(())
}
