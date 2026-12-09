//! Port of Symfony\Component\AssetMapper\Compressor\ZopfliCompressor.php:
//! the `zopfli` command only (upstream's extension has no stream wrapper
//! yet).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Compressor/ZopfliCompressor.php

use super::CompressorInterface;
use super::compressor_trait::{CompressorTrait, Spec, SupportedCompressorInterface};
use crate::exception::Result;

pub(crate) struct Zopfli;

impl Spec for Zopfli {
    // not supported yet https://github.com/kjdev/php-ext-zopfli/issues/23
    const WRAPPER: &'static str = "";
    const COMMAND: &'static str = "zopfli";
    const PHP_EXTENSION: &'static str = "";
    const FILE_EXTENSION: &'static str = "gz";

    fn wrapper_registered() -> bool {
        false
    }

    /// `createStreamContext()` throws `BadMethodCallException`; with no
    /// wrapper, it is never called.
    fn compress_bytes(_contents: &[u8]) -> std::io::Result<Vec<u8>> {
        Err(std::io::Error::other("Extension is not supported yet."))
    }

    fn binary_command(executable: &[u8], path: &[u8]) -> Vec<Vec<u8>> {
        [executable, b"--", path].map(<[u8]>::to_vec).to_vec()
    }
}

/// `final class ZopfliCompressor`.
#[derive(Debug)]
pub struct ZopfliCompressor(CompressorTrait<Zopfli>);

impl Default for ZopfliCompressor {
    fn default() -> Self {
        Self::new(None)
    }
}

impl ZopfliCompressor {
    /// `new ZopfliCompressor($executable)`.
    pub fn new(executable: Option<&[u8]>) -> Self {
        Self(CompressorTrait::new(executable))
    }
}

impl CompressorInterface for ZopfliCompressor {
    fn compress(&self, path: &[u8]) -> Result<()> {
        self.0.compress(path)
    }
}

impl SupportedCompressorInterface for ZopfliCompressor {
    fn get_unsupported_reason(&self) -> Option<String> {
        self.0.get_unsupported_reason()
    }
}
