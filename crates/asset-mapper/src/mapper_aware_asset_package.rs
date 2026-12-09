//! Port of Symfony\Component\AssetMapper\MapperAwareAssetPackage.php: an
//! asset package that serves mapped assets at their public (digested)
//! path, without a second version, and through the front controller
//! when the dev server serves them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper MapperAwareAssetPackage.php

use std::fmt;
use std::sync::Arc;

use symfony_asset::PackageInterface;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;

use crate::AssetMapperInterface;

/// `final class MapperAwareAssetPackage`.
pub struct MapperAwareAssetPackage {
    inner_package: Arc<dyn PackageInterface>,
    asset_mapper: Arc<dyn AssetMapperInterface>,
    request_stack: Option<RequestStack>,
    dev_server_prefix: Option<Vec<u8>>,
    inner_package_without_version: Option<Arc<dyn PackageInterface>>,
    public_prefix: Option<Vec<u8>>,
}

impl fmt::Debug for MapperAwareAssetPackage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MapperAwareAssetPackage")
            .field(
                "dev_server_prefix",
                &self
                    .dev_server_prefix
                    .as_deref()
                    .map(String::from_utf8_lossy),
            )
            .field(
                "public_prefix",
                &self.public_prefix.as_deref().map(String::from_utf8_lossy),
            )
            .finish_non_exhaustive()
    }
}

/// `'/'.trim($prefix, '/').'/'`.
fn slashed(prefix: &[u8]) -> Vec<u8> {
    [b"/".as_slice(), trim_slashes(prefix), b"/"].concat()
}

/// `trim($text, '/')`.
fn trim_slashes(mut text: &[u8]) -> &[u8] {
    while let Some(rest) = text.strip_prefix(b"/") {
        text = rest;
    }
    while let Some(rest) = text.strip_suffix(b"/") {
        text = rest;
    }
    text
}

impl MapperAwareAssetPackage {
    /// `new MapperAwareAssetPackage($innerPackage, $assetMapper,
    /// $requestStack, $devServerPublicPrefix, $innerPackageWithoutVersion,
    /// $publicPrefix)`: the dev server's public prefix is `None` when it
    /// is disabled; the package without version is `None` when the Asset
    /// component is not configured; the public prefix tells a path the
    /// mapper already resolved.
    pub fn new(
        inner_package: Arc<dyn PackageInterface>,
        asset_mapper: Arc<dyn AssetMapperInterface>,
        request_stack: Option<RequestStack>,
        dev_server_public_prefix: Option<&[u8]>,
        inner_package_without_version: Option<Arc<dyn PackageInterface>>,
        public_prefix: Option<&[u8]>,
    ) -> Self {
        Self {
            inner_package,
            asset_mapper,
            request_stack,
            dev_server_prefix: dev_server_public_prefix.map(slashed),
            inner_package_without_version,
            public_prefix: public_prefix.map(slashed),
        }
    }

    /// The front controller of the main request: its base URL after its
    /// base path, without slashes (`''` without a request).
    fn front_controller(&self) -> symfony_asset::Result<Vec<u8>> {
        let Some(request) = self
            .request_stack
            .as_ref()
            .and_then(RequestStack::get_main_request)
        else {
            return Ok(Vec::new());
        };
        let (base_url, base_path) = request.with_mut(|request: &mut Request| {
            Ok::<_, symfony_http_foundation::exception::Error>((
                request.get_base_url()?.as_bytes().to_vec(),
                request.get_base_path()?.as_bytes().to_vec(),
            ))
        })?;
        // substr() past the end is ''
        let rest = base_url.get(base_path.len()..).unwrap_or_default();
        Ok(trim_slashes(rest).to_vec())
    }
}

impl PackageInterface for MapperAwareAssetPackage {
    fn get_version(&self, path: &[u8]) -> symfony_asset::Result<Vec<u8>> {
        self.inner_package.get_version(path)
    }

    fn get_url(&self, path: &[u8]) -> symfony_asset::Result<Vec<u8>> {
        let public_path = self
            .asset_mapper
            .get_public_path(path)
            .map_err(|e| {
                symfony_asset::Error::new(symfony_asset::Class::Passed, e.message().to_vec())
            })?
            // `if ($publicPath)`: '' and '0' are false
            .filter(|public_path| !public_path.is_empty() && public_path != b"0");

        let slashed_path = [b"/".as_slice(), path].concat();

        // the content hash is the version, so the configured strategy must not add a second one.
        // The import map renders public paths, which the mapper does not resolve again, hence the prefix test.
        // The package must be picked before the block below prepends the front controller.
        let resolved = public_path.is_some()
            || self
                .public_prefix
                .as_ref()
                .is_some_and(|prefix| slashed_path.starts_with(prefix));
        let package = if resolved {
            self.inner_package_without_version
                .as_ref()
                .unwrap_or(&self.inner_package)
        } else {
            &self.inner_package
        };

        let mut path = match &public_path {
            Some(public_path) => {
                let mut trimmed = public_path.as_slice();
                while let Some(rest) = trimmed.strip_prefix(b"/") {
                    trimmed = rest;
                }
                trimmed.to_vec()
            }
            None => path.to_vec(),
        };

        if let Some(prefix) = &self.dev_server_prefix
            && [b"/".as_slice(), &path].concat().starts_with(prefix)
        {
            // the dev server serves those assets through the kernel, so the front controller must be part of the URL
            let front_controller = self.front_controller()?;

            if !front_controller.is_empty() {
                path = [front_controller.as_slice(), b"/", &path].concat();
            }
        }

        package.get_url(&path)
    }
}
