//! Port of Symfony\Component\Asset\PathPackage.php: a package whose
//! relative paths are under a base path (and the request's base path).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset PathPackage.php

use std::sync::Arc;

use crate::context::ContextInterface;
use crate::exception::Result;
use crate::package::{Package, PackageInterface};
use crate::php::{ltrim, rtrim};
use crate::version_strategy::VersionStrategyInterface;

/// `class PathPackage extends Package`.
#[derive(Debug, Clone)]
pub struct PathPackage {
    package: Package,
    base_path: Vec<u8>,
}

impl PathPackage {
    /// `new PathPackage($basePath, $versionStrategy, $context)`: the base
    /// path gets one leading and one trailing slash.
    pub fn new(
        base_path: &[u8],
        version_strategy: Arc<dyn VersionStrategyInterface>,
        context: Option<Arc<dyn ContextInterface>>,
    ) -> Self {
        // `!$basePath`: "" and "0" are falsy.
        let base_path = if base_path.is_empty() || base_path == b"0" {
            b"/".to_vec()
        } else {
            let mut slashed = Vec::with_capacity(base_path.len() + 2);
            if base_path.first() != Some(&b'/') {
                slashed.push(b'/');
            }
            slashed.extend_from_slice(base_path);
            let mut trimmed = rtrim(&slashed, b'/').to_vec();
            trimmed.push(b'/');
            trimmed
        };
        Self {
            package: Package::new(version_strategy, context),
            base_path,
        }
    }

    /// `getBasePath()`: the context's base path, then this package's.
    pub fn get_base_path(&self) -> Result<Vec<u8>> {
        let mut base_path = self.package.get_context().get_base_path()?;
        base_path.extend_from_slice(&self.base_path);
        Ok(base_path)
    }
}

impl PackageInterface for PathPackage {
    fn get_version(&self, path: &[u8]) -> Result<Vec<u8>> {
        self.package.get_version(path)
    }

    fn get_url(&self, path: &[u8]) -> Result<Vec<u8>> {
        let versioned_path = self.package.get_url(path)?;

        // if absolute or begins with /, we're done
        if Package::is_absolute_url(&versioned_path) || versioned_path.first() == Some(&b'/') {
            return Ok(versioned_path);
        }

        let mut url = self.get_base_path()?;
        url.extend_from_slice(ltrim(&versioned_path, b'/'));
        Ok(url)
    }
}
