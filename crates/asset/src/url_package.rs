//! Port of Symfony\Component\Asset\UrlPackage.php: a package whose
//! relative paths are under one of several base URLs, with the HTTPS
//! ones for a secure request.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset UrlPackage.php

use std::sync::Arc;

use crate::context::ContextInterface;
use crate::exception::{Class, Error, Result};
use crate::package::{Package, PackageInterface};
use crate::php::rtrim;
use crate::version_strategy::VersionStrategyInterface;

/// `class UrlPackage extends Package`.
#[derive(Debug, Clone)]
pub struct UrlPackage {
    package: Package,
    base_urls: Vec<Vec<u8>>,
    ssl_package: Option<Box<Self>>,
}

impl UrlPackage {
    /// `new UrlPackage($baseUrls, $versionStrategy, $context)`: at least
    /// one base URL, each with a scheme or starting with `//` (or empty).
    pub fn new(
        base_urls: &[&[u8]],
        version_strategy: Arc<dyn VersionStrategyInterface>,
        context: Option<Arc<dyn ContextInterface>>,
    ) -> Result<Self> {
        let package = Package::new(Arc::clone(&version_strategy), context);

        if base_urls.is_empty() {
            return Err(Error::new(
                Class::Logic,
                "You must provide at least one base URL.",
            ));
        }

        let trimmed = base_urls
            .iter()
            .map(|base_url| rtrim(base_url, b'/').to_vec())
            .collect();

        let ssl_urls = get_ssl_urls(base_urls)?;
        let ssl_package = if !ssl_urls.is_empty() && ssl_urls.len() != base_urls.len() {
            let ssl_urls: Vec<&[u8]> = ssl_urls.iter().map(Vec::as_slice).collect();
            Some(Box::new(Self::new(&ssl_urls, version_strategy, None)?))
        } else {
            None
        };

        Ok(Self {
            package,
            base_urls: trimmed,
            ssl_package,
        })
    }

    /// `getBaseUrl($path)`: the only base URL, or the one `path` chooses.
    pub fn get_base_url(&self, path: &[u8]) -> Vec<u8> {
        let index = if self.base_urls.len() == 1 {
            0
        } else {
            self.choose_base_url(path.split(|&b| b == b'#').next().unwrap_or_default())
        };
        self.base_urls.get(index).cloned().unwrap_or_default()
    }

    /// `chooseBaseUrl($path)`: `abs(crc32($path)) % count($baseUrls)`.
    pub fn choose_base_url(&self, path: &[u8]) -> usize {
        let count = u32::try_from(self.base_urls.len())
            .unwrap_or(u32::MAX)
            .max(1);
        // crc32() is never negative on 64-bit PHP, so abs() keeps it.
        usize::try_from(crc32fast::hash(path) % count).unwrap_or(0)
    }
}

/// `getSslUrls($urls)`: the HTTPS, protocol-relative and empty URLs; a
/// URL without a scheme is refused.
fn get_ssl_urls(urls: &[&[u8]]) -> Result<Vec<Vec<u8>>> {
    let mut ssl_urls = Vec::new();
    for &url in urls {
        if url.starts_with(b"https://") || url.starts_with(b"//") || url.is_empty() {
            ssl_urls.push(url.to_vec());
        } else if !has_scheme(url) {
            return Err(Error::new(
                Class::InvalidArgument,
                format!(r#""{}" is not a valid URL."#, String::from_utf8_lossy(url)),
            ));
        }
    }
    Ok(ssl_urls)
}

/// `parse_url($url, PHP_URL_SCHEME)` is truthy.
fn has_scheme(url: &[u8]) -> bool {
    php2rs_compatibility_tools::value::url::parse_url(url)
        .and_then(|parts| parts.scheme)
        .is_some_and(|scheme| !scheme.is_empty() && scheme != b"0")
}

impl PackageInterface for UrlPackage {
    fn get_version(&self, path: &[u8]) -> Result<Vec<u8>> {
        self.package.get_version(path)
    }

    fn get_url(&self, path: &[u8]) -> Result<Vec<u8>> {
        if Package::is_absolute_url(path) {
            return Ok(path.to_vec());
        }

        if let Some(ssl_package) = &self.ssl_package
            && self.package.get_context().is_secure()?
        {
            return ssl_package.get_url(path);
        }

        let mut url = self.package.get_version_strategy().apply_version(path)?;

        if Package::is_absolute_url(&url) {
            return Ok(url);
        }

        if url.first().is_some_and(|&first| first != b'/') {
            url.insert(0, b'/');
        }

        let mut full = self.get_base_url(path);
        full.extend_from_slice(&url);
        Ok(full)
    }
}
