//! Port of Symfony\Component\AssetMapper\Path\PublicAssetsPathResolverInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Path/PublicAssetsPathResolverInterface.php

/// `interface PublicAssetsPathResolverInterface`.
pub trait PublicAssetsPathResolverInterface: Send + Sync {
    /// `resolvePublicPath($logicalPath)`: the public path for a logical
    /// path, e.g. `/assets/images/foo.png`.
    fn resolve_public_path(&self, logical_path: &[u8]) -> Vec<u8>;
}
