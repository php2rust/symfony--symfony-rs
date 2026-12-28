//! Port of Symfony\Component\AssetMapper\ImportMap\ImportMapUpdateChecker.php:
//! the latest version of each remote package on the npm registry, and
//! the kind of update it is.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/ImportMapUpdateChecker.php

use std::cmp::Ordering;
use std::fmt;
use std::sync::Arc;

use composer_semver::VersionParser;
use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use psr_log::LoggerInterface;
use symfony_clock::SharedClock;
use symfony_http_client::HttpClient;
use symfony_http_client::contracts::{HttpClientInterface, Response};

use super::batch_http_client::BatchHttpClient;
use super::import_map_version_checker::{compare_strings, compare_versions, split_pre_release};
use super::{ImportMapConfig, PackageUpdateInfo};
use crate::exception::{Class, Error, Result};
use crate::php::version_compare;

const URL_PACKAGE_METADATA: &str = "https://registry.npmjs.org/%s";

/// The abbreviated metadata carries `dist-tags` but omits per-version
/// publish times, so it is only enough when the minimum release age is
/// disabled.
const NPM_ABBREVIATED_ACCEPT_HEADER: &str = "application/vnd.npm.install-v1+json";

/// The full packument (default `application/json`) is the only document
/// that exposes the `time` map required to honor the minimum release age.
const NPM_FULL_PACKUMENT_ACCEPT_HEADER: &str = "application/json";

/// What `ImportMapManager` and `importmap:outdated` call on an
/// `ImportMapUpdateChecker`, which upstream's tests mock.
pub trait UpdateChecker: Send + Sync {
    /// `getMinimumReleaseAge()`.
    fn get_minimum_release_age(&self) -> i64;

    /// `getAvailableUpdates($packages)`.
    fn get_available_updates(
        &self,
        packages: &[&[u8]],
    ) -> Result<Vec<(Vec<u8>, PackageUpdateInfo)>>;
}

impl UpdateChecker for ImportMapUpdateChecker {
    fn get_minimum_release_age(&self) -> i64 {
        Self::get_minimum_release_age(self)
    }

    fn get_available_updates(
        &self,
        packages: &[&[u8]],
    ) -> Result<Vec<(Vec<u8>, PackageUpdateInfo)>> {
        Self::get_available_updates(self, packages)
    }
}

fn s(bytes: &[u8]) -> std::borrow::Cow<'_, str> {
    String::from_utf8_lossy(bytes)
}

/// `class ImportMapUpdateChecker`.
pub struct ImportMapUpdateChecker {
    import_map_config_reader: Arc<dyn ImportMapConfig>,
    http_client: BatchHttpClient,
    clock: Option<SharedClock>,
    minimum_release_age: i64,
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl fmt::Debug for ImportMapUpdateChecker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImportMapUpdateChecker")
            .finish_non_exhaustive()
    }
}

/// `getVersionCore($version)`.
fn get_version_core(version: &[u8]) -> &[u8] {
    split_pre_release(version).0
}

/// `getVersionPart($version, $part)`.
fn get_version_part(version: &[u8], part: usize) -> &[u8] {
    get_version_core(version)
        .split(|&c| c == b'.')
        .nth(part)
        .unwrap_or(version)
}

impl ImportMapUpdateChecker {
    /// `new ImportMapUpdateChecker($importMapConfigReader, $httpClient)`:
    /// `HttpClient::create()` when no client is given.
    pub fn new(
        import_map_config_reader: Arc<dyn ImportMapConfig>,
        http_client: Option<Arc<dyn HttpClientInterface>>,
    ) -> Result<Self> {
        let http_client = match http_client {
            Some(client) => client,
            None => Arc::new(HttpClient::create(PhpArray::new(), 6, 50)?),
        };
        Ok(Self {
            import_map_config_reader,
            http_client: BatchHttpClient::new(http_client),
            clock: None,
            minimum_release_age: 0,
            logger: None,
        })
    }

    /// The constructor's `$clock`, `$minimumReleaseAge` (the minimum age,
    /// in seconds, that a package version must have to be eligible for an
    /// update; 0, the default, disables the check) and `$logger`.
    #[must_use]
    pub fn with_minimum_release_age(
        mut self,
        clock: Option<SharedClock>,
        minimum_release_age: i64,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        self.clock = clock;
        self.minimum_release_age = minimum_release_age;
        self.logger = logger;
        self
    }

    /// `getMinimumReleaseAge()`.
    pub fn get_minimum_release_age(&self) -> i64 {
        self.minimum_release_age
    }

    /// `getAvailableUpdates($packages)`: by import name; all remote
    /// packages, or those whose package or import name is listed.
    pub fn get_available_updates(
        &self,
        packages: &[&[u8]],
    ) -> Result<Vec<(Vec<u8>, PackageUpdateInfo)>> {
        let entries = self.import_map_config_reader.get_entries()?;
        let mut update_infos: Vec<(Vec<u8>, PackageUpdateInfo)> = Vec::new();
        let mut responses: Vec<(Vec<u8>, Response)> = Vec::new();
        for entry in &entries {
            if !entry.is_remote_package() {
                continue;
            }
            let package_name = entry.get_package_name();
            if !packages.is_empty()
                && !packages.contains(&package_name.as_slice())
                && !packages.contains(&entry.import_name.as_slice())
            {
                continue;
            }

            let url = URL_PACKAGE_METADATA.replace("%s", &s(&package_name));
            let mut headers = PhpArray::new();
            let accept = if self.minimum_release_age == 0 {
                NPM_ABBREVIATED_ACCEPT_HEADER
            } else {
                NPM_FULL_PACKUMENT_ACCEPT_HEADER
            };
            headers.insert("Accept", Value::from(accept));
            let mut options = PhpArray::new();
            options.insert("headers", Value::Array(headers));
            let response = self.http_client.request("GET", url.as_bytes(), options)?;
            match responses
                .iter_mut()
                .find(|(name, _)| *name == entry.import_name)
            {
                Some(slot) => slot.1 = response,
                None => responses.push((entry.import_name.clone(), response)),
            }
        }

        for (import_name, response) in responses {
            let entry = entries.get(&import_name)?;
            let package_name = entry.get_package_name();
            let unable = || {
                Error::new(
                    Class::PhpRuntime,
                    format!(
                        "Unable to get latest version for package \"{}\".",
                        s(&package_name)
                    ),
                )
            };
            if response.get_status_code()? != 200 {
                return Err(unable());
            }
            let current_version = entry.version.clone().unwrap_or_default();
            let mut update_info =
                PackageUpdateInfo::new(package_name.clone(), current_version, None, None);
            // any \Exception becomes the RuntimeException
            match self.read_metadata(&response, &mut update_info) {
                Ok(true) => {}
                Ok(false) => continue,
                // a TypeError is an \Error, which the catch lets through
                Err(e) if e.class() == Class::PhpError => return Err(e),
                Err(e) => return Err(unable().with_previous(Some(e))),
            }
            update_infos.push((import_name, update_info));
        }

        Ok(update_infos)
    }

    /// Sets the versions and the update type from the registry's answer;
    /// `false` when it declares no latest version.
    fn read_metadata(
        &self,
        response: &Response,
        update_info: &mut PackageUpdateInfo,
    ) -> Result<bool> {
        let content = response.get_content(true)?;
        let metadata =
            php2rs_compatibility_tools::value::json::decode_assoc(content.as_bytes(), 512, false)
                .unwrap_or(Value::Null);
        let Value::Array(metadata) = &metadata else {
            // a TypeError, without its "called in" location
            return Err(Error::new(
                Class::PhpError,
                format!(
                    "Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapUpdateChecker::getLatestVersion(): Argument #1 ($metadata) must be of type array, {} given",
                    crate::php::debug_type(&metadata)
                ),
            ));
        };
        let declared_latest = declared_latest(metadata)?;
        let Some(declared_latest) = declared_latest else {
            return Ok(false);
        };

        // Under a minimum release age, a package can legitimately have no eligible
        // version yet: report it as up to date rather than dropping it, so that
        // "importmap:outdated" can still name the version being held back.
        let latest_version = self
            .get_latest_version(metadata, &declared_latest)?
            .unwrap_or_else(|| {
                if let Some(logger) = &self.logger {
                    logger.warning(
                        r#"No stable version of package "{package}" is older than the configured minimum release age ({age} seconds)."#,
                        psr_log::context([
                            (
                                "package",
                                psr_log::ContextValue::from(s(&update_info.package_name).as_ref()),
                            ),
                            ("age", psr_log::ContextValue::from(php2rs_compatibility_tools::value::Value::Int(self.minimum_release_age))),
                        ]),
                    );
                }
                update_info.current_version.clone()
            });

        update_info.withheld_version =
            Some(declared_latest).filter(|declared| *declared != latest_version);
        let update_type = Self::get_update_type(&update_info.current_version, &latest_version);
        update_info.latest_version = Some(latest_version);
        update_info.update_type = Some(update_type?.as_bytes().to_vec());
        Ok(true)
    }

    /// `getLatestVersion($metadata)`: the declared latest version, or,
    /// under a minimum release age, the newest stable version that is old
    /// enough and not after the declared one.
    fn get_latest_version(&self, metadata: &PhpArray, latest: &[u8]) -> Result<Option<Vec<u8>>> {
        if self.minimum_release_age == 0 {
            return Ok(Some(latest.to_vec()));
        }

        let (now, microseconds) = match &self.clock {
            Some(clock) => {
                let now = clock.now();
                (now.get_timestamp(), now.get_microsecond())
            }
            None => (php2rs_compatibility_tools::value::clock::time(), 0),
        };
        let boundary = (now.saturating_sub(self.minimum_release_age), microseconds);

        // `time` records a publish timestamp for every version plus the `created`/`modified`
        // meta keys, and also keeps unpublished versions that are absent from `versions`.
        let empty = PhpArray::new();
        let array = |name: &str| match metadata.get(&Key::from(name)) {
            Some(Value::Array(array)) => array.clone(),
            _ => empty.clone(),
        };
        let published_versions = array("versions");
        let times = array("time");
        let mut times: Vec<(&Key, &Value)> = times
            .iter()
            .filter(|(version, _)| !matches!(&*version.bytes(), b"created" | b"modified"))
            .collect();
        times.sort_by(|(a, _), (b, _)| version_compare(&a.bytes(), &b.bytes()).cmp(&0));

        for (version, timestamp) in times.into_iter().rev() {
            if published_versions
                .get(version)
                .is_none_or(|published| matches!(published, Value::Null))
            {
                continue; // unpublished/removed version, not installable
            }
            let version = version.bytes();
            if version_compare(&version, latest) > 0 {
                continue; // never exceed the declared latest stable
            }
            if !is_stable_version(&version) {
                continue; // ignore prereleases (alpha/beta/rc/dev/canary/next/...)
            }
            let timestamp = timestamp
                .to_php_string()
                .map_or_default(|text| s(text.as_bytes()).into_owned());
            let published = DateTimeImmutable::new(&timestamp, None)
                .map_err(|e| Error::new(Class::PhpRuntime, e.to_string()))?;
            if (published.get_timestamp(), published.get_microsecond()) <= boundary {
                return Ok(Some(version.into_owned()));
            }
        }

        Ok(None)
    }

    /// `getUpdateType($currentVersion, $latestVersion)`.
    fn get_update_type(current_version: &[u8], latest_version: &[u8]) -> Result<&'static str> {
        match compare_versions(current_version, latest_version) {
            Ordering::Greater => return Ok(PackageUpdateInfo::UPDATE_TYPE_DOWNGRADE),
            Ordering::Equal => return Ok(PackageUpdateInfo::UPDATE_TYPE_UP_TO_DATE),
            Ordering::Less => {}
        }
        let is_lower = |part| {
            let current = get_version_part(current_version, part);
            compare_strings(current, get_version_part(latest_version, part)).is_lt()
        };
        if is_lower(0) {
            return Ok(PackageUpdateInfo::UPDATE_TYPE_MAJOR);
        }
        // like npm and Composer, ^0.186.0 excludes 0.187.0 and ^0.0.3 excludes 0.0.4
        if is_lower(1) {
            return Ok(if current_version.starts_with(b"0.") {
                PackageUpdateInfo::UPDATE_TYPE_MAJOR
            } else {
                PackageUpdateInfo::UPDATE_TYPE_MINOR
            });
        }
        if is_lower(2) {
            return Ok(if current_version.starts_with(b"0.0.") {
                PackageUpdateInfo::UPDATE_TYPE_MAJOR
            } else {
                PackageUpdateInfo::UPDATE_TYPE_PATCH
            });
        }
        if get_version_core(current_version) == get_version_core(latest_version) {
            // only the pre-release differs: npm and Composer both accept 2.0.0-beta.4 and 2.0.0 for ^2.0.0-beta.3
            return Ok(PackageUpdateInfo::UPDATE_TYPE_PATCH);
        }

        Err(Error::new(
            Class::PhpLogic,
            format!(
                "Unable to determine update type for \"{}\" and \"{}\".",
                s(current_version),
                s(latest_version)
            ),
        ))
    }
}

/// `isStableVersion($version)`: a `SemVer` prerelease is anything after a
/// hyphen (rc/beta/canary/next/...), which `parseStability()` does not
/// always flag (e.g. `canary`); both signals are refused.
fn is_stable_version(version: &[u8]) -> bool {
    !version.contains(&b'-') && VersionParser::parse_stability(&s(version)) == "stable"
}

/// `$metadata['dist-tags']['latest'] ?? null`, passed to `string`
/// parameters: a scalar is its string form (no `strict_types`), anything
/// else PHP's `TypeError`.
fn declared_latest(metadata: &PhpArray) -> Result<Option<Vec<u8>>> {
    let latest = match metadata.get(&Key::from_bytes(b"dist-tags")) {
        Some(Value::Array(tags)) => tags.get(&Key::from_bytes(b"latest")),
        _ => None,
    };
    match latest {
        None | Some(Value::Null) => Ok(None),
        Some(latest @ (Value::String(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_))) => {
            Ok(Some(
                latest
                    .to_php_string()
                    .map_or_default(|text| text.as_bytes().to_vec()),
            ))
        }
        Some(other) => Err(Error::new(
            Class::PhpError,
            format!(
                "Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapUpdateChecker::getLatestVersion(): Return value must be of type ?string, {} returned",
                crate::php::debug_type(other)
            ),
        )),
    }
}
