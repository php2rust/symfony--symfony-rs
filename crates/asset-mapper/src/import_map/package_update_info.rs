//! Port of Symfony\Component\AssetMapper\ImportMap\PackageUpdateInfo.php:
//! the latest version of a package and the kind of update it is.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/PackageUpdateInfo.php

/// `class PackageUpdateInfo`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageUpdateInfo {
    pub package_name: Vec<u8>,
    pub current_version: Vec<u8>,
    pub latest_version: Option<Vec<u8>>,
    pub update_type: Option<Vec<u8>>,
    /// The version published by the registry that the minimum release
    /// age keeps out of reach.
    pub withheld_version: Option<Vec<u8>>,
}

impl PackageUpdateInfo {
    pub const UPDATE_TYPE_DOWNGRADE: &'static str = "downgrade";
    pub const UPDATE_TYPE_UP_TO_DATE: &'static str = "up-to-date";
    pub const UPDATE_TYPE_MAJOR: &'static str = "major";
    pub const UPDATE_TYPE_MINOR: &'static str = "minor";
    pub const UPDATE_TYPE_PATCH: &'static str = "patch";

    /// `new PackageUpdateInfo($packageName, $currentVersion,
    /// $latestVersion, $updateType)`.
    pub fn new(
        package_name: impl Into<Vec<u8>>,
        current_version: impl Into<Vec<u8>>,
        latest_version: Option<&[u8]>,
        update_type: Option<&[u8]>,
    ) -> Self {
        Self {
            package_name: package_name.into(),
            current_version: current_version.into(),
            latest_version: latest_version.map(<[u8]>::to_vec),
            update_type: update_type.map(<[u8]>::to_vec),
            withheld_version: None,
        }
    }

    /// The constructor's `$withheldVersion`.
    #[must_use]
    pub fn with_withheld_version(mut self, withheld_version: Option<&[u8]>) -> Self {
        self.withheld_version = withheld_version.map(<[u8]>::to_vec);
        self
    }

    /// `hasUpdate()`: neither a downgrade nor up to date (an unknown
    /// update type, null included, is an update).
    pub fn has_update(&self) -> bool {
        !matches!(
            self.update_type.as_deref(),
            Some(t) if t == Self::UPDATE_TYPE_DOWNGRADE.as_bytes()
                || t == Self::UPDATE_TYPE_UP_TO_DATE.as_bytes()
        )
    }
}
