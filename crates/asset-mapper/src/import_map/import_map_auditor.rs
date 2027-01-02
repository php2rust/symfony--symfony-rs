//! Port of Symfony\Component\AssetMapper\ImportMap\ImportMapAuditor.php:
//! the GitHub security advisories that affect the remote packages.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/ImportMapAuditor.php

use std::fmt;
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_http_client::HttpClient;
use symfony_http_client::contracts::HttpClientInterface;

use super::import_map_version_checker::compare_versions;
use super::{ImportMapConfig, ImportMapPackageAudit, ImportMapPackageAuditVulnerability};
use crate::exception::{Class, Error, Result};
use crate::php::{compile, group};

const AUDIT_URL: &str = "https://api.github.com/advisories";

static NEXT_LINK: LazyLock<Result<Pcre>> =
    LazyLock::new(|| compile(br#"/<([^>]++)>; rel="next"/"#));

/// `class ImportMapAuditor`.
pub struct ImportMapAuditor {
    config_reader: Arc<dyn ImportMapConfig>,
    http_client: Arc<dyn HttpClientInterface>,
}

impl fmt::Debug for ImportMapAuditor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImportMapAuditor").finish_non_exhaustive()
    }
}

fn get<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    match value {
        Value::Array(array) => array
            .get(&Key::from_bytes(key.as_bytes()))
            .filter(|v| !matches!(v, Value::Null)),
        _ => None,
    }
}

/// A string field (`null` when absent).
fn text(value: &Value, key: &str) -> Option<Vec<u8>> {
    get(value, key)
        .and_then(Value::to_php_string)
        .map(|text| text.as_bytes().to_vec())
}

fn s(bytes: &[u8]) -> std::borrow::Cow<'_, str> {
    String::from_utf8_lossy(bytes)
}

impl ImportMapAuditor {
    /// `new ImportMapAuditor($configReader, $httpClient)`:
    /// `HttpClient::create()` when no client is given.
    pub fn new(
        config_reader: Arc<dyn ImportMapConfig>,
        http_client: Option<Arc<dyn HttpClientInterface>>,
    ) -> Result<Self> {
        let http_client = match http_client {
            Some(client) => client,
            None => Arc::new(HttpClient::create(PhpArray::new(), 6, 50)?),
        };
        Ok(Self {
            config_reader,
            http_client,
        })
    }

    /// `audit()`: one audit per package version, in import map order.
    pub fn audit(&self) -> Result<Vec<ImportMapPackageAudit>> {
        let entries = self.config_reader.get_entries()?;

        let mut package_audits: Vec<(Vec<u8>, ImportMapPackageAudit)> = Vec::new();
        let mut installed: Vec<(Vec<u8>, Vec<Vec<u8>>)> = Vec::new();
        for entry in &entries {
            if !entry.is_remote_package() {
                continue;
            }
            let version = entry.version.clone().unwrap_or_default();

            let package_name = entry.get_package_name();
            let package_version = [package_name.as_slice(), b"@", &version].concat();
            // a package can have several entries, e.g. for its JavaScript
            // and for its CSS
            if package_audits
                .iter()
                .any(|(key, _)| *key == package_version)
            {
                continue;
            }
            package_audits.push((
                package_version,
                ImportMapPackageAudit::new(package_name.clone(), Some(&version), Vec::new()),
            ));
            match installed.iter_mut().find(|(name, _)| *name == package_name) {
                Some((_, versions)) => versions.push(version),
                None => installed.push((package_name, vec![version])),
            }
        }

        let mut advisories = PhpArray::new();
        // GitHub rejects the URLs that are longer than 8 KB
        for affects in package_audits.chunks(100) {
            self.fetch_advisories(affects, &mut advisories)?;
        }

        for advisory in advisories.values() {
            let vulnerabilities = match get(advisory, "vulnerabilities") {
                Some(Value::Array(vulnerabilities)) => vulnerabilities.values().cloned().collect(),
                _ => Vec::new(),
            };
            for vulnerability in &vulnerabilities {
                let Some(package) = get(vulnerability, "package") else {
                    continue;
                };
                if text(package, "ecosystem").as_deref() != Some(b"npm".as_slice()) {
                    continue;
                }
                let package = text(package, "name").unwrap_or_default();
                let Some((_, versions)) = installed.iter().find(|(name, _)| *name == package)
                else {
                    continue;
                };
                let range = text(vulnerability, "vulnerable_version_range");
                for version in versions {
                    if version.is_empty() || version.as_slice() == b"0" {
                        continue;
                    }
                    if !Self::version_matches(version, range.as_deref().unwrap_or(b">= *"))? {
                        continue;
                    }
                    let key = [package.as_slice(), b"@", version].concat();
                    let found = ImportMapPackageAuditVulnerability {
                        ghsa_id: text(advisory, "ghsa_id").unwrap_or_default(),
                        cve_id: text(advisory, "cve_id"),
                        url: text(advisory, "url").unwrap_or_default(),
                        summary: text(advisory, "summary").unwrap_or_default(),
                        severity: text(advisory, "severity").unwrap_or_default(),
                        vulnerable_version_range: range.clone(),
                        first_patched_version: text(vulnerability, "first_patched_version"),
                    };
                    if let Some((_, audit)) =
                        package_audits.iter_mut().find(|(name, _)| *name == key)
                    {
                        *audit = audit.with_vulnerability(found);
                    }
                }
            }
        }

        Ok(package_audits.into_iter().map(|(_, audit)| audit).collect())
    }

    /// The advisories of some package versions, page by page, into
    /// `advisories` by their id.
    fn fetch_advisories(
        &self,
        affects: &[(Vec<u8>, ImportMapPackageAudit)],
        advisories: &mut PhpArray,
    ) -> Result<()> {
        let affects: Vec<&[u8]> = affects.iter().map(|(key, _)| key.as_slice()).collect();
        // @see https://docs.github.com/en/rest/security-advisories/global-advisories?apiVersion=2022-11-28#list-global-security-advisories
        let mut query = PhpArray::new();
        query.insert("affects", Value::string(affects.join(&b","[..])));
        query.insert("per_page", Value::Int(100));
        let mut options = PhpArray::new();
        options.insert("query", Value::Array(query));
        let mut url = AUDIT_URL.as_bytes().to_vec();

        loop {
            let response = self.http_client.request("GET", &url, options)?;

            let status = response.get_status_code()?;
            if status != 200 {
                let message = [
                    format!("Error {status} auditing packages. Response: ").as_bytes(),
                    response.get_content(false)?.as_bytes(),
                ]
                .concat();
                return Err(Error::new(Class::Runtime, message));
            }

            for advisory in response.to_array(true)?.values() {
                let id = text(advisory, "ghsa_id").unwrap_or_default();
                advisories.insert(Key::from_bytes(&id), advisory.clone());
            }

            // the URL of the next page has the query already
            let headers = response.get_headers(true)?;
            let links: Vec<Vec<u8>> = match headers.get(&Key::from("link")) {
                Some(Value::Array(links)) => links
                    .values()
                    .filter_map(Value::to_php_string)
                    .map(|link| link.as_bytes().to_vec())
                    .collect(),
                _ => Vec::new(),
            };
            let links = links.join(&b", "[..]);
            let groups = NEXT_LINK
                .as_ref()
                .map_err(Clone::clone)?
                .captures_from(&links, 0)
                .map_err(|e| Error::new(Class::PhpRuntime, e.0))?;
            match groups.and_then(|groups| group(&links, &groups, 1)) {
                Some(next) => url = next.to_vec(),
                None => return Ok(()),
            }
            options = PhpArray::new();
        }
    }

    /// `versionMatches($version, $ranges)`: every comma-separated
    /// `operator version` (a bare version is `= version`) holds.
    fn version_matches(version: &[u8], ranges: &[u8]) -> Result<bool> {
        for range_string in ranges.split(|&c| c == b',') {
            let trimmed = range_string.trim_ascii();
            let range: Vec<&[u8]> = trimmed.split(|&c| c == b' ').collect();
            let (operator, other) = match range.as_slice() {
                [single] => (b"=".as_slice(), *single),
                [operator, other, ..] => (*operator, *other),
                [] => (b"=".as_slice(), b"".as_slice()),
            };

            let result = compare_versions(version, other);
            let holds = match operator {
                b"<" => result.is_lt(),
                b"<=" => result.is_le(),
                b">" => result.is_gt(),
                b">=" => result.is_ge(),
                b"=" => result.is_eq(),
                _ => {
                    return Err(Error::new(
                        Class::UnhandledMatchError,
                        format!("Unhandled match case '{}'", s(operator)),
                    ));
                }
            };
            if !holds {
                return Ok(false);
            }
        }

        Ok(true)
    }
}
