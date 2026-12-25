//! Port of Symfony\Component\Asset\PackageInterface.php and Package.php:
//! an asset package, its version strategy and its context.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset PackageInterface.php Package.php

use std::fmt;
use std::sync::Arc;

use crate::context::{ContextInterface, NullContext};
use crate::exception::Result;
use crate::version_strategy::VersionStrategyInterface;

/// `interface PackageInterface`.
pub trait PackageInterface: Send + Sync {
    /// `getVersion($path)`: the asset version for a path.
    fn get_version(&self, path: &[u8]) -> Result<Vec<u8>>;

    /// `getUrl($path)`: an absolute or root-relative public path.
    fn get_url(&self, path: &[u8]) -> Result<Vec<u8>>;
}

/// `class Package`: the version strategy's path, unless the path is an
/// absolute URL.
#[derive(Clone)]
pub struct Package {
    version_strategy: Arc<dyn VersionStrategyInterface>,
    context: Arc<dyn ContextInterface>,
}

impl fmt::Debug for Package {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Package").finish_non_exhaustive()
    }
}

impl Package {
    /// `new Package($versionStrategy, $context)`; no context is a
    /// [`NullContext`].
    pub fn new(
        version_strategy: Arc<dyn VersionStrategyInterface>,
        context: Option<Arc<dyn ContextInterface>>,
    ) -> Self {
        Self {
            version_strategy,
            context: context.unwrap_or_else(|| Arc::new(NullContext)),
        }
    }

    /// `getContext()`.
    pub fn get_context(&self) -> &dyn ContextInterface {
        self.context.as_ref()
    }

    /// `getVersionStrategy()`.
    pub fn get_version_strategy(&self) -> &dyn VersionStrategyInterface {
        self.version_strategy.as_ref()
    }

    /// `isAbsoluteUrl($url)`: it contains `://` or starts with `//`.
    pub fn is_absolute_url(url: &[u8]) -> bool {
        let starts_with = |prefix: &[u8]| {
            url.get(..prefix.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
        };
        if starts_with(b"data:") || starts_with(b"//") {
            return true;
        }
        let Some(colon) = url.iter().position(|&b| b == b':') else {
            return false;
        };
        let scheme = &url[..colon];
        scheme.first().is_some_and(u8::is_ascii_alphabetic)
            && scheme
                .iter()
                .all(|b| b.is_ascii_alphanumeric() || b"+.-".contains(b))
            && url[colon + 1..].starts_with(b"//")
    }
}

impl PackageInterface for Package {
    fn get_version(&self, path: &[u8]) -> Result<Vec<u8>> {
        self.version_strategy.get_version(path)
    }

    fn get_url(&self, path: &[u8]) -> Result<Vec<u8>> {
        if Self::is_absolute_url(path) {
            return Ok(path.to_vec());
        }

        self.version_strategy.apply_version(path)
    }
}
