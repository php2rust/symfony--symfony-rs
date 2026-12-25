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

use php_value::{Key, PhpArray, Value};
use symfony_http_client::HttpClient;
use symfony_http_client::contracts::{HttpClientInterface, Response};

use super::batch_http_client::BatchHttpClient;
use super::import_map_version_checker::{compare_strings, compare_versions, split_pre_release};
use super::{ImportMapConfig, PackageUpdateInfo};
use crate::exception::{Class, Error, Result};

const URL_PACKAGE_METADATA: &str = "https://registry.npmjs.org/%s";

fn s(bytes: &[u8]) -> std::borrow::Cow<'_, str> {
    String::from_utf8_lossy(bytes)
}

/// `class ImportMapUpdateChecker`.
pub struct ImportMapUpdateChecker {
    import_map_config_reader: Arc<dyn ImportMapConfig>,
    http_client: BatchHttpClient,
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
        })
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
            headers.insert("Accept", Value::from("application/vnd.npm.install-v1+json"));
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
            let latest = (|| -> Result<(Vec<u8>, &'static str)> {
                let content = response.get_content(true)?;
                let latest_version = latest_version(content.as_bytes())?;
                let update_type =
                    Self::get_update_type(&update_info.current_version, &latest_version)?;
                Ok((latest_version, update_type))
            })();
            match latest {
                Ok((latest_version, update_type)) => {
                    update_info.latest_version = Some(latest_version);
                    update_info.update_type = Some(update_type.as_bytes().to_vec());
                }
                // a TypeError is an \Error, which the catch lets through
                Err(e) if e.class() == Class::PhpError => return Err(e),
                Err(e) => return Err(unable().with_previous(Some(e))),
            }
            update_infos.push((import_name, update_info));
        }

        Ok(update_infos)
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

/// `json_decode($content, true)['dist-tags']['latest']`, passed to the
/// `string` parameter of `getUpdateType()`: a scalar is its string form
/// (no `strict_types`), anything else PHP's `TypeError` (without its
/// "called in" location).
fn latest_version(content: &[u8]) -> Result<Vec<u8>> {
    let latest = match php_value::json::decode_assoc(content, 512, false) {
        Ok(Value::Array(data)) => match data.get(&Key::from_bytes(b"dist-tags")) {
            Some(Value::Array(tags)) => tags.get(&Key::from_bytes(b"latest")).cloned(),
            _ => None,
        },
        _ => None,
    }
    .unwrap_or(Value::Null);
    match &latest {
        Value::String(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_) => Ok(latest
            .to_php_string()
            .map_or_default(|text| text.as_bytes().to_vec())),
        other => Err(Error::new(
            Class::PhpError,
            format!(
                "Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapUpdateChecker::getUpdateType(): Argument #2 ($latestVersion) must be of type string, {} given",
                crate::php::debug_type(other)
            ),
        )),
    }
}
