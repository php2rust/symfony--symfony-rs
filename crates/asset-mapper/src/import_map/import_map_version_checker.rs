//! Port of Symfony\Component\AssetMapper\ImportMap\ImportMapVersionChecker.php:
//! the dependencies of the remote packages, checked against the npm
//! registry's constraints for them.
//!
//! [`VersionChecker`] is the class as a type the commands take, so that
//! their tests can give a stub, as upstream's tests mock the class.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/ImportMapVersionChecker.php

use std::cmp::Ordering;
use std::fmt;
use std::sync::{Arc, LazyLock};

use composer_semver::Semver;
use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::numeric::float_to_string;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_http_client::HttpClient;
use symfony_http_client::contracts::{HttpClientInterface, Response};

use super::batch_http_client::{BatchHttpClient, throw_first_error};
use super::{ImportMapConfig, PackageDownloader, PackageVersionProblem};
use crate::exception::{Class, Error, Result};
use crate::php::{compile, group, version_compare};

/// `compareVersions($version1, $version2)`: compares two npm versions using
/// the semver precedence rules, where pre-releases come before their
/// release.
pub fn compare_versions(version: &[u8], other: &[u8]) -> Ordering {
    let (core, pre_release) = split_pre_release(version);
    let (other_core, other_pre_release) = split_pre_release(other);

    let cores = version_compare(core, other_core).cmp(&0);
    if cores.is_ne() {
        return cores;
    }
    let (Some(pre_release), Some(other_pre_release)) = (pre_release, other_pre_release) else {
        return pre_release.is_none().cmp(&other_pre_release.is_none());
    };

    let is_number = |text: &[u8]| !text.is_empty() && text.iter().all(u8::is_ascii_digit);
    let identifiers: Vec<&[u8]> = pre_release.split(|&c| c == b'.').collect();
    let other_identifiers: Vec<&[u8]> = other_pre_release.split(|&c| c == b'.').collect();
    identifiers
        .iter()
        .zip(&other_identifiers)
        .map(|(a, b)| match (is_number(a), is_number(b)) {
            (true, true) => compare_strings(a, b),
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (false, false) => a.cmp(b),
        })
        .find(|order| order.is_ne())
        .unwrap_or_else(|| identifiers.len().cmp(&other_identifiers.len()))
}

/// `explode('-', $version, 2) + [1 => null]`.
pub(super) fn split_pre_release(version: &[u8]) -> (&[u8], Option<&[u8]>) {
    match version.iter().position(|&c| c == b'-') {
        Some(dash) => (&version[..dash], Some(&version[dash + 1..])),
        None => (version, None),
    }
}

/// `$a <=> $b` on two strings (numeric strings compare as numbers).
pub(super) fn compare_strings(a: &[u8], b: &[u8]) -> Ordering {
    php2rs_compatibility_tools::value::ops::compare(
        &Value::string(a.to_vec()),
        &Value::string(b.to_vec()),
    )
}

const PACKAGE_METADATA_PATTERN: &str = "https://registry.npmjs.org/%package%/%version%";

static NOT_COMPOSER: LazyLock<Result<Pcre>> = LazyLock::new(|| compile(br"/^(git|http|file):/"));
static RANGE_HYPHEN: LazyLock<Result<Pcre>> =
    LazyLock::new(|| compile(br"/\s+-\s*|-\s+|(?<![^\s|])(v?\d+(?:\.[\dx*]+)?)-/"));
static UNKNOWN_PRE_RELEASE: LazyLock<Result<Pcre>> = LazyLock::new(|| {
    compile(br"/(\d+\.\d+\.\d+)-(?!(?:alpha|beta|rc)(?:[.-]?\d+)*(?![\w.-]))[\w.-]+/i")
});
static TILDE_MINOR: LazyLock<Result<Pcre>> = LazyLock::new(|| compile(br"/^~(\d+)\.(\d+)$/"));
static VERSION_PREFIX: LazyLock<Result<Pcre>> = LazyLock::new(|| compile(br"/\bv(?=\d)/"));

/// What the commands call on an `ImportMapVersionChecker`.
pub trait VersionChecker: Send + Sync {
    /// `checkVersions()`.
    fn check_versions(&self) -> Result<Vec<PackageVersionProblem>>;
}

/// `class ImportMapVersionChecker`.
pub struct ImportMapVersionChecker {
    import_map_config_reader: Arc<dyn ImportMapConfig>,
    package_downloader: Arc<dyn PackageDownloader>,
    http_client: BatchHttpClient,
}

impl fmt::Debug for ImportMapVersionChecker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImportMapVersionChecker")
            .finish_non_exhaustive()
    }
}

fn s(bytes: &[u8]) -> std::borrow::Cow<'_, str> {
    String::from_utf8_lossy(bytes)
}

fn pattern(regex: &'static LazyLock<Result<Pcre>>) -> Result<&'static Pcre> {
    regex.as_ref().map_err(Clone::clone)
}

/// `preg_match($pattern, $subject, $matches)`: the groups on a match.
fn preg_match(
    regex: &'static LazyLock<Result<Pcre>>,
    subject: &[u8],
) -> Result<Option<php2rs_compatibility_tools::regex::Groups>> {
    pattern(regex)?
        .captures_from(subject, 0)
        .map_err(|e| Error::new(Class::PhpRuntime, e.0))
}

/// `preg_replace($pattern, $replacement, $subject)`.
fn preg_replace(
    regex: &'static LazyLock<Result<Pcre>>,
    replacement: &[u8],
    subject: &[u8],
) -> Result<Vec<u8>> {
    pattern(regex)?
        .replace(subject, replacement)
        .map_err(|e| Error::new(Class::PhpRuntime, e.0))
}

/// `(string) ($digits + 1)`: a float past `PHP_INT_MAX`.
fn next_number(digits: &[u8]) -> String {
    let digits = s(digits);
    match digits.parse::<i64>().ok().and_then(|n| n.checked_add(1)) {
        Some(next) => next.to_string(),
        None => float_to_string(digits.parse::<f64>().unwrap_or(f64::INFINITY) + 1.0),
    }
}

/// `str_replace($search, $replace, $subject)` on bytes.
fn str_replace(search: &[u8], replace: &[u8], subject: &[u8]) -> Vec<u8> {
    if search.is_empty() {
        return subject.to_vec();
    }
    let mut out = Vec::with_capacity(subject.len());
    let mut rest = subject;
    while let Some(at) = rest
        .windows(search.len())
        .position(|window| window == search)
    {
        out.extend_from_slice(&rest[..at]);
        out.extend_from_slice(replace);
        rest = &rest[at + search.len()..];
    }
    out.extend_from_slice(rest);
    out
}

/// `trim($string)`: PHP's default characters (" \n\r\t\v\0").
fn trim(string: &[u8]) -> &[u8] {
    let blank = |c: &u8| matches!(c, b' ' | b'\n' | b'\r' | b'\t' | 0x0b | 0);
    let start = string
        .iter()
        .position(|c| !blank(c))
        .unwrap_or(string.len());
    let end = string
        .iter()
        .rposition(|c| !blank(c))
        .map_or(start, |end| end + 1);
    &string[start..end]
}

/// A value passed to a `string` parameter (no `strict_types`): a scalar
/// is its string form, anything else PHP's `TypeError` (without its
/// "called in" location).
fn string_argument(value: &Value, function: &str, argument: &str) -> Result<Vec<u8>> {
    match value {
        Value::String(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_) => Ok(value
            .to_php_string()
            .map_or_default(|text| text.as_bytes().to_vec())),
        other => Err(Error::new(
            Class::PhpError,
            format!(
                "Symfony\\Component\\AssetMapper\\ImportMap\\{function}(): Argument {argument} must be of type string, {} given",
                crate::php::debug_type(other)
            ),
        )),
    }
}

/// `array_merge($data['dependencies'] ?? [], $data['peerDependencies']
/// ?? [])`: string keys are replaced, integer keys renumbered.
fn package_dependencies(data: &Value) -> Result<PhpArray> {
    let mut merged = PhpArray::new();
    for (position, name) in ["dependencies", "peerDependencies"].into_iter().enumerate() {
        let part = match data {
            Value::Array(data) => data.get(&Key::from_bytes(name.as_bytes())),
            _ => None,
        };
        match part {
            None | Some(Value::Null) => {}
            Some(Value::Array(part)) => {
                for (key, value) in part.iter() {
                    match key {
                        Key::Int(_) => {
                            // a list never reaches PHP_INT_MAX entries
                            let _ = merged.push(value.clone());
                        }
                        Key::Str(_) => merged.insert(key.clone(), value.clone()),
                    }
                }
            }
            Some(other) => {
                return Err(Error::new(
                    Class::PhpError,
                    format!(
                        "array_merge(): Argument #{} must be of type array, {} given",
                        position + 1,
                        crate::php::debug_type(other)
                    ),
                ));
            }
        }
    }
    Ok(merged)
}

impl ImportMapVersionChecker {
    /// `new ImportMapVersionChecker($importMapConfigReader,
    /// $packageDownloader, $httpClient)`: `HttpClient::create()` when no
    /// client is given.
    pub fn new(
        import_map_config_reader: Arc<dyn ImportMapConfig>,
        package_downloader: Arc<dyn PackageDownloader>,
        http_client: Option<Arc<dyn HttpClientInterface>>,
    ) -> Result<Self> {
        let http_client = match http_client {
            Some(client) => client,
            None => Arc::new(HttpClient::create(PhpArray::new(), 6, 50)?),
        };
        Ok(Self {
            import_map_config_reader,
            package_downloader,
            http_client: BatchHttpClient::new(http_client),
        })
    }

    /// `convertNpmConstraint($versionConstraint)`: an npm version
    /// constraint in Composer's syntax; `None` for one that has none (a
    /// tag, a URL or a GitHub shorthand).
    pub fn convert_npm_constraint(version_constraint: &[u8]) -> Result<Option<Vec<u8>>> {
        // special npm constraint that don't translate to composer
        if version_constraint == b"latest"
            || version_constraint == b"next"
            || preg_match(&NOT_COMPOSER, version_constraint)?.is_some()
            || version_constraint.contains(&b'/')
        {
            // GitHub shorthand like user/repo
            return Ok(None);
        }

        // mark ranges with a slash: other hyphens follow a full version and
        // start a pre-release
        let version_constraint = preg_replace(&RANGE_HYPHEN, b"$1/", version_constraint)?;
        // use the lowest stability for the pre-releases that Composer can't
        // parse
        let version_constraint =
            preg_replace(&UNKNOWN_PRE_RELEASE, b"$1-dev", &version_constraint)?;
        let mut processed_segments: Vec<Vec<u8>> = Vec::new();

        for segment in version_constraint.split(|&c| c == b' ') {
            if segment.contains(&b'/') {
                // This is a range
                let mut parts = segment.split(|&c| c == b'/');
                let start = parts.next().unwrap_or_default();
                let end = parts.next().unwrap_or_default();
                let mut range = Self::clean_version_segment(trim(start))?;
                range.extend_from_slice(b" - ");
                range.extend(Self::clean_version_segment(trim(end))?);
                processed_segments.push(range);
            } else if let Some(groups) = preg_match(&TILDE_MINOR, segment)? {
                // Handle the tilde when only major.minor specified
                let major = group(segment, &groups, 1).unwrap_or_default();
                let minor = group(segment, &groups, 2).unwrap_or_default();
                processed_segments.push([b">=", major, b".", minor, b".0"].concat());
                let next_minor = next_number(minor);
                processed_segments.push([b"<", major, b".", next_minor.as_bytes(), b".0"].concat());
            } else {
                processed_segments.push(Self::clean_version_segment(segment)?);
            }
        }

        Ok(Some(processed_segments.join(&b' ')))
    }

    /// `cleanVersionSegment($segment)`.
    fn clean_version_segment(segment: &[u8]) -> Result<Vec<u8>> {
        let segment = preg_replace(&VERSION_PREFIX, b"", segment)?;
        Ok(str_replace(b".x", b".*", &segment))
    }

    /// `isVersionSatisfied($versionConstraint, $version)`: a constraint
    /// or version Composer cannot parse is not satisfied.
    fn is_version_satisfied(version_constraint: &[u8], version: Option<&[u8]>) -> Result<bool> {
        let Some(version) = version.filter(|version| !version.is_empty() && *version != b"0")
        else {
            return Ok(false);
        };

        // if version isn't parseable/convertible, assume it's not satisfied
        let Some(version_constraint) = Self::convert_npm_constraint(version_constraint)? else {
            return Ok(false);
        };

        match Semver::satisfies(&s(version), &s(&version_constraint)) {
            Ok(satisfied) => Ok(satisfied),
            Err(composer_semver::Error::UnexpectedValue(_)) => Ok(false),
            Err(e) => Err(Error::new(Class::PhpLogic, e.message().to_owned())),
        }
    }
}

impl VersionChecker for ImportMapVersionChecker {
    fn check_versions(&self) -> Result<Vec<PackageVersionProblem>> {
        let entries = self.import_map_config_reader.get_entries()?;

        // by package name, in the order of the first entry of each
        let mut packages: Vec<(Vec<u8>, Response, Vec<Vec<u8>>)> = Vec::new();
        for entry in &entries {
            if !entry.is_remote_package() {
                continue;
            }

            let dependencies = self
                .package_downloader
                .get_dependencies(&entry.import_name)?;
            if dependencies.is_empty() {
                continue;
            }

            let package_name = entry.get_package_name();

            let url = str_replace(
                b"%version%",
                entry.version.as_deref().unwrap_or_default(),
                &str_replace(
                    b"%package%",
                    &package_name,
                    PACKAGE_METADATA_PATTERN.as_bytes(),
                ),
            );
            let response = self.http_client.request("GET", &url, PhpArray::new())?;
            match packages.iter_mut().find(|(name, ..)| *name == package_name) {
                Some(slot) => {
                    slot.1 = response;
                    slot.2 = dependencies;
                }
                None => packages.push((package_name, response, dependencies)),
            }
        }

        let mut errors: Vec<(Vec<u8>, Response)> = Vec::new();
        let mut problems = Vec::new();
        for (package_name, response, dependencies) in packages {
            if response.get_status_code()? != 200 {
                errors.push((package_name, response));
                continue;
            }

            let content = response.get_content(true)?;
            let data = php2rs_compatibility_tools::value::json::decode_assoc(
                content.as_bytes(),
                512,
                false,
            )
            .unwrap_or(Value::Null);
            // dependencies seem to be found in both places
            let package_dependencies = package_dependencies(&data)?;

            for dependency_name in dependencies {
                // dependency is not in the import map
                if !entries.has(&dependency_name) {
                    let dependency_version_constraint =
                        match package_dependencies.get(&Key::from_bytes(&dependency_name)) {
                            None | Some(Value::Null) => b"unknown".to_vec(),
                            Some(value) => string_argument(
                                value,
                                "PackageVersionProblem::__construct",
                                "#3 ($requiredVersionConstraint)",
                            )?,
                        };
                    problems.push(PackageVersionProblem::new(
                        package_name.clone(),
                        dependency_name,
                        dependency_version_constraint,
                        None,
                    ));

                    continue;
                }

                let dependency_entry = entries.get(&dependency_name)?;

                // local entries have no version to check and no package name to resolve
                if !dependency_entry.is_remote_package() {
                    continue;
                }

                let dependency_package_name = dependency_entry.get_package_name();

                let dependency_version_constraint =
                    match package_dependencies.get(&Key::from_bytes(&dependency_package_name)) {
                        None | Some(Value::Null) => continue,
                        Some(value) => value,
                    };
                let constraint = string_argument(
                    dependency_version_constraint,
                    "ImportMapVersionChecker::isVersionSatisfied",
                    "#1 ($versionConstraint)",
                )?;

                if !Self::is_version_satisfied(&constraint, dependency_entry.version.as_deref())? {
                    problems.push(PackageVersionProblem::new(
                        package_name.clone(),
                        dependency_package_name,
                        constraint,
                        dependency_entry.version.as_deref(),
                    ));
                }
            }
        }

        throw_first_error(&errors, |status, packages| {
            format!("Error {status} finding metadata for package \"{packages}\". Response: ")
        })?;

        Ok(problems)
    }
}
