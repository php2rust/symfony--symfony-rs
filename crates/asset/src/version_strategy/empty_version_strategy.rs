//! Port of Symfony\Component\Asset\VersionStrategy\EmptyVersionStrategy.php:
//! no version.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset VersionStrategy/EmptyVersionStrategy.php

use super::VersionStrategyInterface;
use crate::exception::Result;

/// `class EmptyVersionStrategy`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EmptyVersionStrategy;

impl VersionStrategyInterface for EmptyVersionStrategy {
    fn get_version(&self, _path: &[u8]) -> Result<Vec<u8>> {
        Ok(Vec::new())
    }

    fn apply_version(&self, path: &[u8]) -> Result<Vec<u8>> {
        Ok(path.to_vec())
    }
}
