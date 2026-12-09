//! Port of Symfony\Component\AssetMapper\Compressor\GzipCompressor.php:
//! zopfli when it is supported, else gzip (the `compress.zlib` stream
//! wrapper, which flate2 does here, level 9).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Compressor/GzipCompressor.php

use std::io::Write;
use std::sync::Arc;

use psr_log::LoggerInterface;

use super::compressor_trait::{CompressorTrait, Spec, SupportedCompressorInterface};
use super::{CompressorInterface, ZopfliCompressor};
use crate::exception::Result;

pub(crate) struct Gzip;

impl Spec for Gzip {
    const WRAPPER: &'static str = "compress.zlib";
    const COMMAND: &'static str = "gzip";
    const PHP_EXTENSION: &'static str = "zlib";
    const FILE_EXTENSION: &'static str = "gz";

    fn wrapper_registered() -> bool {
        true
    }

    /// `stream_context_create(['zlib' => ['level' => 9]])`: a gzip file
    /// (`gzopen()`'s header names Unix as the system).
    fn compress_bytes(contents: &[u8]) -> std::io::Result<Vec<u8>> {
        let mut encoder = flate2::GzBuilder::new()
            .operating_system(3)
            .write(Vec::new(), flate2::Compression::new(9));
        encoder.write_all(contents)?;
        encoder.finish()
    }

    fn binary_command(executable: &[u8], path: &[u8]) -> Vec<Vec<u8>> {
        [executable, b"--best", b"--force", b"--keep", b"--", path]
            .map(<[u8]>::to_vec)
            .to_vec()
    }
}

/// `final class GzipCompressor`.
pub struct GzipCompressor {
    base: CompressorTrait<Gzip>,
    zopfli_compressor: Arc<ZopfliCompressor>,
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl std::fmt::Debug for GzipCompressor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GzipCompressor").finish_non_exhaustive()
    }
}

impl Default for GzipCompressor {
    fn default() -> Self {
        Self::new(Arc::new(ZopfliCompressor::default()), None, None)
    }
}

impl GzipCompressor {
    /// `new GzipCompressor($zopfliCompressor, $executable, $logger)`.
    pub fn new(
        zopfli_compressor: Arc<ZopfliCompressor>,
        executable: Option<&[u8]>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            base: CompressorTrait::new(executable),
            zopfli_compressor,
            logger,
        }
    }
}

impl CompressorInterface for GzipCompressor {
    fn compress(&self, path: &[u8]) -> Result<()> {
        if let Some(unsupported_reason) = self.zopfli_compressor.get_unsupported_reason() {
            if let Some(logger) = &self.logger {
                logger.warning(&unsupported_reason, Vec::new());
            }
            return self.base.compress(path);
        }

        self.zopfli_compressor.compress(path)
    }
}

impl SupportedCompressorInterface for GzipCompressor {
    fn get_unsupported_reason(&self) -> Option<String> {
        self.zopfli_compressor.get_unsupported_reason()?;

        self.base.get_unsupported_reason()
    }
}
