//! Port of Symfony\Component\AssetMapper\Path\PublicAssetsFilesystemInterface.php:
//! writes files to the public assets directory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Path/PublicAssetsFilesystemInterface.php

use crate::exception::Result;

/// `interface PublicAssetsFilesystemInterface`.
pub trait PublicAssetsFilesystemInterface: Send + Sync {
    /// `write($path, $contents)`.
    fn write(&self, path: &[u8], contents: &[u8]) -> Result<()>;

    /// `copy($originPath, $path)`.
    fn copy(&self, origin_path: &[u8], path: &[u8]) -> Result<()>;

    /// `getDestinationPath()`: the public directory.
    fn get_destination_path(&self) -> Vec<u8>;
}
