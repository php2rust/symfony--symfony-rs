//! Port of Symfony\Component\AssetMapper\ImportMap\PackageVersionProblem.php:
//! a dependency of a package that is not in the importmap, or that is
//! installed at a version the package does not accept.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/PackageVersionProblem.php

/// `final class PackageVersionProblem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageVersionProblem {
    pub package_name: Vec<u8>,
    pub dependency_package_name: Vec<u8>,
    pub required_version_constraint: Vec<u8>,
    /// `null`: the dependency is not in the importmap.
    pub installed_version: Option<Vec<u8>>,
}

impl PackageVersionProblem {
    /// `new PackageVersionProblem($packageName, $dependencyPackageName,
    /// $requiredVersionConstraint, $installedVersion)`.
    pub fn new(
        package_name: impl Into<Vec<u8>>,
        dependency_package_name: impl Into<Vec<u8>>,
        required_version_constraint: impl Into<Vec<u8>>,
        installed_version: Option<&[u8]>,
    ) -> Self {
        Self {
            package_name: package_name.into(),
            dependency_package_name: dependency_package_name.into(),
            required_version_constraint: required_version_constraint.into(),
            installed_version: installed_version.map(<[u8]>::to_vec),
        }
    }
}
