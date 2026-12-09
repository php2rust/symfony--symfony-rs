//! Port of Symfony\Component\AssetMapper\Compressor\ZstandardCompressor.php:
//! the `compress.zstd` stream wrapper (the zstd crate, with the `zstd`
//! feature) at `ZSTD_COMPRESS_LEVEL_MAX`, else the `zstd` command.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Compressor/ZstandardCompressor.php

use super::CompressorInterface;
use super::compressor_trait::{CompressorTrait, Spec, SupportedCompressorInterface};
use crate::exception::Result;

pub(crate) struct Zstandard;

impl Spec for Zstandard {
    const WRAPPER: &'static str = "compress.zstd";
    const COMMAND: &'static str = "zstd";
    const PHP_EXTENSION: &'static str = "zstd";
    const FILE_EXTENSION: &'static str = "zst";

    fn wrapper_registered() -> bool {
        cfg!(feature = "zstd")
    }

    #[cfg(feature = "zstd")]
    fn compress_bytes(contents: &[u8]) -> std::io::Result<Vec<u8>> {
        // ZSTD_COMPRESS_LEVEL_MAX
        zstd::encode_all(contents, *zstd::compression_level_range().end())
    }

    #[cfg(not(feature = "zstd"))]
    fn compress_bytes(_contents: &[u8]) -> std::io::Result<Vec<u8>> {
        Err(std::io::Error::other("the zstd feature is off"))
    }

    fn binary_command(executable: &[u8], path: &[u8]) -> Vec<Vec<u8>> {
        let output = [path, b".zst"].concat();
        vec![
            executable.to_vec(),
            b"-19".to_vec(),
            b"--force".to_vec(),
            b"-o".to_vec(),
            output,
            b"--".to_vec(),
            path.to_vec(),
        ]
    }
}

/// `final class ZstandardCompressor`.
#[derive(Debug)]
pub struct ZstandardCompressor(CompressorTrait<Zstandard>);

impl Default for ZstandardCompressor {
    fn default() -> Self {
        Self::new(None)
    }
}

impl ZstandardCompressor {
    /// `new ZstandardCompressor($executable)`.
    pub fn new(executable: Option<&[u8]>) -> Self {
        Self(CompressorTrait::new(executable))
    }
}

impl CompressorInterface for ZstandardCompressor {
    fn compress(&self, path: &[u8]) -> Result<()> {
        self.0.compress(path)
    }
}

impl SupportedCompressorInterface for ZstandardCompressor {
    fn get_unsupported_reason(&self) -> Option<String> {
        self.0.get_unsupported_reason()
    }
}
