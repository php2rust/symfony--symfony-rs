//! Port of Symfony\Component\Asset\VersionStrategy\VersionStrategyInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset VersionStrategy/VersionStrategyInterface.php

use crate::exception::Result;

/// `interface VersionStrategyInterface`. A strategy may throw (a missing
/// manifest in strict mode), so both methods return a [`Result`].
pub trait VersionStrategyInterface: Send + Sync {
    /// `getVersion($path)`: the asset version for a path.
    fn get_version(&self, path: &[u8]) -> Result<Vec<u8>>;

    /// `applyVersion($path)`: the path with its version.
    fn apply_version(&self, path: &[u8]) -> Result<Vec<u8>>;
}
