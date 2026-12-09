//! Port of Symfony\Component\AssetMapper\Path\PublicAssetsPathResolver.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Path/PublicAssetsPathResolver.php

use super::PublicAssetsPathResolverInterface;

/// `class PublicAssetsPathResolver`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicAssetsPathResolver {
    public_prefix: Vec<u8>,
}

impl Default for PublicAssetsPathResolver {
    /// `new PublicAssetsPathResolver()`: the prefix `/assets/`.
    fn default() -> Self {
        Self::new(b"/assets/")
    }
}

impl PublicAssetsPathResolver {
    /// `new PublicAssetsPathResolver($publicPrefix)`: the prefix starts
    /// and ends with exactly one slash.
    pub fn new(public_prefix: &[u8]) -> Self {
        let trimmed = trim_slashes(public_prefix);
        let mut prefix = Vec::with_capacity(trimmed.len() + 2);
        prefix.push(b'/');
        prefix.extend_from_slice(trimmed);
        prefix.push(b'/');
        Self {
            public_prefix: prefix,
        }
    }
}

fn trim_slashes(s: &[u8]) -> &[u8] {
    let start = s.iter().position(|&c| c != b'/').unwrap_or(s.len());
    let end = s.iter().rposition(|&c| c != b'/').map_or(start, |i| i + 1);
    &s[start..end]
}

impl PublicAssetsPathResolverInterface for PublicAssetsPathResolver {
    fn resolve_public_path(&self, logical_path: &[u8]) -> Vec<u8> {
        let start = logical_path
            .iter()
            .position(|&c| c != b'/')
            .unwrap_or(logical_path.len());
        let mut path = self.public_prefix.clone();
        path.extend_from_slice(&logical_path[start..]);
        path
    }
}
