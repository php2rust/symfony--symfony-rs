//! Port of Symfony\Component\Asset\Packages.php: the default package and
//! the named ones.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset Packages.php

use std::fmt;
use std::sync::Arc;

use crate::exception::{Class, Error, Result};
use crate::package::PackageInterface;

/// `class Packages`.
#[derive(Clone, Default)]
pub struct Packages {
    default_package: Option<Arc<dyn PackageInterface>>,
    packages: Vec<(Vec<u8>, Arc<dyn PackageInterface>)>,
}

impl fmt::Debug for Packages {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Packages")
            .field("default", &self.default_package.is_some())
            .field(
                "packages",
                &self
                    .packages
                    .iter()
                    .map(|(name, _)| String::from_utf8_lossy(name))
                    .collect::<Vec<_>>(),
            )
            .finish()
    }
}

impl Packages {
    /// `new Packages($defaultPackage, $packages)`.
    pub fn new(
        default_package: Option<Arc<dyn PackageInterface>>,
        packages: impl IntoIterator<Item = (Vec<u8>, Arc<dyn PackageInterface>)>,
    ) -> Self {
        let mut this = Self {
            default_package,
            packages: Vec::new(),
        };
        for (name, package) in packages {
            this.add_package(name, package);
        }
        this
    }

    /// `setDefaultPackage($defaultPackage)`.
    pub fn set_default_package(&mut self, default_package: Arc<dyn PackageInterface>) {
        self.default_package = Some(default_package);
    }

    /// `addPackage($name, $package)`: replaces a package of that name.
    pub fn add_package(&mut self, name: impl Into<Vec<u8>>, package: Arc<dyn PackageInterface>) {
        let name = name.into();
        if let Some(slot) = self.packages.iter_mut().find(|(n, _)| *n == name) {
            slot.1 = package;
        } else {
            self.packages.push((name, package));
        }
    }

    /// `getPackage($name)`: the default package without a name.
    pub fn get_package(&self, name: Option<&[u8]>) -> Result<Arc<dyn PackageInterface>> {
        let Some(name) = name else {
            return self.default_package.clone().ok_or_else(|| {
                Error::new(
                    Class::Logic,
                    "There is no default asset package, configure one first.",
                )
            });
        };

        self.packages
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, package)| Arc::clone(package))
            .ok_or_else(|| {
                Error::new(
                    Class::InvalidArgument,
                    format!(
                        r#"There is no "{}" asset package."#,
                        String::from_utf8_lossy(name)
                    ),
                )
            })
    }

    /// `getVersion($path, $packageName)`.
    pub fn get_version(&self, path: &[u8], package_name: Option<&[u8]>) -> Result<Vec<u8>> {
        self.get_package(package_name)?.get_version(path)
    }

    /// `getUrl($path, $packageName)`.
    pub fn get_url(&self, path: &[u8], package_name: Option<&[u8]>) -> Result<Vec<u8>> {
        self.get_package(package_name)?.get_url(path)
    }
}
