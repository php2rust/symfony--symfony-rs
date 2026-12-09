//! Port of Symfony\Component\AssetMapper\ImportMap\ImportMapPackageAudit.php
//! and ImportMapPackageAuditVulnerability.php: a package's audit and its
//! advisories.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/ImportMapPackageAudit.php ImportMap/ImportMapPackageAuditVulnerability.php

/// `final class ImportMapPackageAuditVulnerability`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportMapPackageAuditVulnerability {
    pub ghsa_id: Vec<u8>,
    pub cve_id: Option<Vec<u8>>,
    pub url: Vec<u8>,
    pub summary: Vec<u8>,
    pub severity: Vec<u8>,
    pub vulnerable_version_range: Option<Vec<u8>>,
    pub first_patched_version: Option<Vec<u8>>,
}

/// `final class ImportMapPackageAudit`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportMapPackageAudit {
    pub package: Vec<u8>,
    pub version: Option<Vec<u8>>,
    pub vulnerabilities: Vec<ImportMapPackageAuditVulnerability>,
}

impl ImportMapPackageAudit {
    /// `new ImportMapPackageAudit($package, $version, $vulnerabilities)`.
    pub fn new(
        package: impl Into<Vec<u8>>,
        version: Option<&[u8]>,
        vulnerabilities: Vec<ImportMapPackageAuditVulnerability>,
    ) -> Self {
        Self {
            package: package.into(),
            version: version.map(<[u8]>::to_vec),
            vulnerabilities,
        }
    }

    /// `withVulnerability($vulnerability)`: a copy with one more.
    #[must_use]
    pub fn with_vulnerability(&self, vulnerability: ImportMapPackageAuditVulnerability) -> Self {
        let mut vulnerabilities = self.vulnerabilities.clone();
        vulnerabilities.push(vulnerability);
        Self::new(
            self.package.clone(),
            self.version.as_deref(),
            vulnerabilities,
        )
    }
}
