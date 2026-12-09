//! Port of Symfony\Component\AssetMapper\Path\LocalPublicAssetsFilesystem.php:
//! writes public assets to a local directory, compressing the files whose
//! extension is listed.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Path/LocalPublicAssetsFilesystem.php

use std::fmt;
use std::sync::Arc;

use symfony_filesystem::Filesystem;

use super::PublicAssetsFilesystemInterface;
use crate::compressor::CompressorInterface;
use crate::exception::Result;

/// `class LocalPublicAssetsFilesystem`.
pub struct LocalPublicAssetsFilesystem {
    public_dir: Vec<u8>,
    compressor: Option<Arc<dyn CompressorInterface>>,
    extensions_to_compress: Vec<Vec<u8>>,
}

impl fmt::Debug for LocalPublicAssetsFilesystem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocalPublicAssetsFilesystem")
            .field("public_dir", &String::from_utf8_lossy(&self.public_dir))
            .finish_non_exhaustive()
    }
}

impl LocalPublicAssetsFilesystem {
    /// `new LocalPublicAssetsFilesystem($publicDir)`.
    pub fn new(public_dir: impl Into<Vec<u8>>) -> Self {
        Self::with_compressor(public_dir, None, Vec::new())
    }

    /// `new LocalPublicAssetsFilesystem($publicDir, $compressor,
    /// $extensionsToCompress)`.
    pub fn with_compressor(
        public_dir: impl Into<Vec<u8>>,
        compressor: Option<Arc<dyn CompressorInterface>>,
        extensions_to_compress: Vec<Vec<u8>>,
    ) -> Self {
        Self {
            public_dir: public_dir.into(),
            compressor,
            extensions_to_compress,
        }
    }

    fn target_path(&self, path: &[u8]) -> Vec<u8> {
        let start = path.iter().position(|&c| c != b'/').unwrap_or(path.len());
        [self.public_dir.as_slice(), b"/", &path[start..]].concat()
    }

    fn compress(&self, target_path: &[u8]) -> Result<()> {
        for ext in &self.extensions_to_compress {
            let suffix = [b".".as_slice(), ext].concat();
            if !target_path.ends_with(&suffix) {
                continue;
            }
            if let Some(compressor) = &self.compressor {
                compressor.compress(target_path)?;
            }
            return Ok(());
        }
        Ok(())
    }
}

impl PublicAssetsFilesystemInterface for LocalPublicAssetsFilesystem {
    fn write(&self, path: &[u8], contents: &[u8]) -> Result<()> {
        let target_path = self.target_path(path);
        Filesystem::new().dump_file(&target_path, contents)?;
        self.compress(&target_path)
    }

    fn copy(&self, origin_path: &[u8], path: &[u8]) -> Result<()> {
        let target_path = self.target_path(path);
        Filesystem::new().copy(origin_path, &target_path, true)?;
        self.compress(&target_path)
    }

    fn get_destination_path(&self) -> Vec<u8> {
        self.public_dir.clone()
    }
}
