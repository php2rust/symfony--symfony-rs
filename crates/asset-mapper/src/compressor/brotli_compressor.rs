//! Port of Symfony\Component\AssetMapper\Compressor\BrotliCompressor.php:
//! the `compress.brotli` stream wrapper (the brotli crate, with the
//! `brotli` feature) at `BROTLI_COMPRESS_LEVEL_MAX`, else the `brotli`
//! command.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Compressor/BrotliCompressor.php

use super::CompressorInterface;
use super::compressor_trait::{CompressorTrait, Spec, SupportedCompressorInterface};
use crate::exception::Result;

pub(crate) struct Brotli;

impl Spec for Brotli {
    const WRAPPER: &'static str = "compress.brotli";
    const COMMAND: &'static str = "brotli";
    const PHP_EXTENSION: &'static str = "brotli";
    const FILE_EXTENSION: &'static str = "br";

    fn wrapper_registered() -> bool {
        cfg!(feature = "brotli")
    }

    #[cfg(feature = "brotli")]
    fn compress_bytes(contents: &[u8]) -> std::io::Result<Vec<u8>> {
        // BROTLI_COMPRESS_LEVEL_MAX, ext-brotli's default window (22 bits)
        let params = brotli::enc::BrotliEncoderParams {
            quality: 11,
            lgwin: 22,
            ..brotli::enc::BrotliEncoderParams::default()
        };
        let mut compressed = Vec::new();
        brotli::BrotliCompress(&mut &contents[..], &mut compressed, &params)?;
        Ok(compressed)
    }

    #[cfg(not(feature = "brotli"))]
    fn compress_bytes(_contents: &[u8]) -> std::io::Result<Vec<u8>> {
        Err(std::io::Error::other("the brotli feature is off"))
    }

    fn binary_command(executable: &[u8], path: &[u8]) -> Vec<Vec<u8>> {
        let output = [b"--output=".as_slice(), path, b".br"].concat();
        vec![
            executable.to_vec(),
            b"--best".to_vec(),
            b"--force".to_vec(),
            output,
            b"--".to_vec(),
            path.to_vec(),
        ]
    }
}

/// `final class BrotliCompressor`.
#[derive(Debug)]
pub struct BrotliCompressor(CompressorTrait<Brotli>);

impl Default for BrotliCompressor {
    fn default() -> Self {
        Self::new(None)
    }
}

impl BrotliCompressor {
    /// `new BrotliCompressor($executable)`.
    pub fn new(executable: Option<&[u8]>) -> Self {
        Self(CompressorTrait::new(executable))
    }
}

impl CompressorInterface for BrotliCompressor {
    fn compress(&self, path: &[u8]) -> Result<()> {
        self.0.compress(path)
    }
}

impl SupportedCompressorInterface for BrotliCompressor {
    fn get_unsupported_reason(&self) -> Option<String> {
        self.0.get_unsupported_reason()
    }
}
