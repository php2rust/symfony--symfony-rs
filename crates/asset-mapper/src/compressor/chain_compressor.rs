//! Port of Symfony\Component\AssetMapper\Compressor\ChainCompressor.php:
//! calls several compressors; by default the supported ones of Brotli,
//! Zstandard and gzip, with a warning for each unsupported one.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Compressor/ChainCompressor.php

use std::sync::{Arc, Mutex, PoisonError};

use psr_log::LoggerInterface;

use super::compressor_trait::SupportedCompressorInterface;
use super::{BrotliCompressor, CompressorInterface, GzipCompressor, ZstandardCompressor};
use crate::exception::Result;

/// `final class ChainCompressor`.
pub struct ChainCompressor {
    compressors: Mutex<Option<Vec<Arc<dyn CompressorInterface>>>>,
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl std::fmt::Debug for ChainCompressor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChainCompressor").finish_non_exhaustive()
    }
}

impl Default for ChainCompressor {
    fn default() -> Self {
        Self::new(None, None)
    }
}

impl ChainCompressor {
    /// `new ChainCompressor($compressors, $logger)`: `None` picks the
    /// supported default compressors at the first `compress()`.
    pub fn new(
        compressors: Option<Vec<Arc<dyn CompressorInterface>>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            compressors: Mutex::new(compressors),
            logger,
        }
    }

    fn default_compressors(&self) -> Vec<Arc<dyn CompressorInterface>> {
        let candidates: [Arc<dyn SupportedCompressorInterface>; 3] = [
            Arc::new(BrotliCompressor::default()),
            Arc::new(ZstandardCompressor::default()),
            Arc::new(GzipCompressor::default()),
        ];
        let mut compressors: Vec<Arc<dyn CompressorInterface>> = Vec::new();
        for compressor in candidates {
            match compressor.get_unsupported_reason() {
                None => compressors.push(compressor),
                Some(unsupported_reason) => {
                    if let Some(logger) = &self.logger {
                        logger.warning(&unsupported_reason, Vec::new());
                    }
                }
            }
        }
        compressors
    }
}

impl CompressorInterface for ChainCompressor {
    fn compress(&self, path: &[u8]) -> Result<()> {
        let compressors = {
            let mut compressors = self
                .compressors
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            compressors
                .get_or_insert_with(|| self.default_compressors())
                .clone()
        };

        for compressor in compressors {
            compressor.compress(path)?;
        }
        Ok(())
    }
}
