//! Port of Symfony\Component\AssetMapper\ImportMap\Resolver\JsDelivrEsmResolver.php:
//! resolves and downloads packages from jsDelivr's `+esm` builds, the
//! packages they import, and the CSS entrypoints and `url()` files of
//! CSS packages.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/Resolver/JsDelivrEsmResolver.php

use std::collections::HashSet;
use std::fmt;
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::regex::{Groups, Pcre};
use php2rs_compatibility_tools::value::url::rawurldecode;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_filesystem::Path;
use symfony_http_client::HttpClient;
use symfony_http_client::contracts::{HttpClientInterface, Response};

use super::{
    DownloadedPackage, PackageResolverInterface, ProgressCallback, ResolvedImportMapPackage,
};
use crate::compiler::parser::JavaScriptImportScanner;
use crate::compiler::{ASSET_URL_PATTERN, asset_url};
use crate::exception::{Class, Error, Result};
use crate::import_map::batch_http_client::{BatchHttpClient, throw_first_error};
use crate::import_map::{ImportMapEntry, ImportMapType, PackageRequireOptions};
use crate::php::{compile, group, preg_match_all, preg_replace_callback};

pub const URL_PATTERN_VERSION: &str = "https://data.jsdelivr.com/v1/packages/npm/%s/resolved";
pub const URL_PATTERN_DIST_CSS: &str = "https://cdn.jsdelivr.net/npm/%s@%s%s";
pub const URL_PATTERN_DIST: &str = "https://cdn.jsdelivr.net/npm/%s@%s%s/+esm";
pub const URL_PATTERN_ENTRYPOINT: &str =
    "https://data.jsdelivr.com/v1/packages/npm/%s@%s/entrypoints";

pub const IMPORT_REGEX: &str = r#"#(?:import\s*(?:[\w$]+,)?(?:(?:\{[^}]*\}|[\w$]+|\*\s*as\s+[\w$]+)\s*\bfrom\s*)?|export\s*(?:\{[^}]*\}|\*)\s*from\s*|import\()("/npm/((?:@[^/]+/)?[^@]+?)(?:@([^/]+))?((?:/[^/]+)*?)/\+esm")(?:\)*)#"#;

/// The files requested so far, with their package.
type RequestedFiles = HashSet<(Vec<u8>, Vec<u8>)>;

const ES_MODULE_SHIMS: &[u8] = b"es-module-shims";

static IMPORT_PATTERN: LazyLock<Result<Pcre>> = LazyLock::new(|| compile(IMPORT_REGEX.as_bytes()));
static CSS_URL_PATTERN: LazyLock<Result<Pcre>> =
    LazyLock::new(|| compile(ASSET_URL_PATTERN.as_bytes()));
static JS_SOURCE_MAP: LazyLock<Result<Pcre>> =
    LazyLock::new(|| compile(br"{//# sourceMappingURL=.*$}m"));
static CSS_SOURCE_MAP: LazyLock<Result<Pcre>> =
    LazyLock::new(|| compile(br"{/\*# sourceMappingURL=[^ ]*+ \*/}"));

fn pattern(pattern: &'static LazyLock<Result<Pcre>>) -> Result<&'static Pcre> {
    pattern.as_ref().map_err(Clone::clone)
}

fn s(bytes: &[u8]) -> std::borrow::Cow<'_, str> {
    String::from_utf8_lossy(bytes)
}

/// `sprintf()` of the URL patterns: each `%s` takes the next argument.
fn url(pattern: &str, arguments: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut arguments = arguments.iter();
    let mut parts = pattern.split("%s");
    if let Some(first) = parts.next() {
        out.extend_from_slice(first.as_bytes());
    }
    for part in parts {
        out.extend_from_slice(arguments.next().copied().unwrap_or_default());
        out.extend_from_slice(part.as_bytes());
    }
    out
}

/// A scalar of a decoded JSON answer as `%s` prints it.
fn text(value: &Value) -> Vec<u8> {
    value
        .to_php_string()
        .map_or_default(|text| text.as_bytes().to_vec())
}

fn get<'a>(array: &'a PhpArray, key: &str) -> Option<&'a Value> {
    array.get(&Key::from_bytes(key.as_bytes()))
}

/// A package to require, and whether it is only imported lazily.
struct Requirement {
    options: PackageRequireOptions,
    is_lazy: bool,
}

/// The extra files of a file, and whether they are only imported lazily.
#[derive(Default)]
struct ExtraFiles(Vec<(Vec<u8>, bool)>);

impl ExtraFiles {
    /// `$extraFiles[$path] = $isLazy && ($extraFiles[$path] ?? true)`.
    fn add(&mut self, path: Vec<u8>, is_lazy: bool) {
        match self.0.iter_mut().find(|(name, _)| *name == path) {
            Some((_, lazy)) => *lazy = *lazy && is_lazy,
            None => self.0.push((path, is_lazy)),
        }
    }
}

/// A package being resolved: its options, the current response, its
/// name and path, and the resolved version.
struct RequiredPackage {
    options: PackageRequireOptions,
    is_lazy: bool,
    response: Response,
    package_name: Vec<u8>,
    file_path: Vec<u8>,
    version: Option<Vec<u8>>,
}

/// An extra file being downloaded.
struct ExtraFileRequest {
    response: Response,
    extra_file: Vec<u8>,
    package_name: Vec<u8>,
    version: Vec<u8>,
    is_lazy: bool,
}

/// `final class JsDelivrEsmResolver`.
pub struct JsDelivrEsmResolver {
    http_client: BatchHttpClient,
}

impl fmt::Debug for JsDelivrEsmResolver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JsDelivrEsmResolver")
            .finish_non_exhaustive()
    }
}

impl JsDelivrEsmResolver {
    /// `new JsDelivrEsmResolver($httpClient)`: `HttpClient::create()`
    /// when none is given.
    pub fn new(http_client: Option<Arc<dyn HttpClientInterface>>) -> Result<Self> {
        let http_client = match http_client {
            Some(client) => client,
            None => Arc::new(HttpClient::create(PhpArray::new(), 6, 50)?),
        };
        Ok(Self {
            http_client: BatchHttpClient::new(http_client),
        })
    }

    fn get(&self, url: &[u8]) -> Result<Response> {
        Ok(self.http_client.request("GET", url, PhpArray::new())?)
    }

    /// `fetchPackageRequirementsFromImports($content)`.
    fn fetch_package_requirements_from_imports(content: &[u8]) -> Result<Vec<Requirement>> {
        // imports from jsdelivr follow a predictable format
        let mut dependencies = Vec::new();
        for groups in preg_match_all(pattern(&IMPORT_PATTERN)?, content)? {
            let part = |n: usize| group(content, &groups, n).unwrap_or_default();
            // `?: null`: "" and "0" are no version
            let version = Some(part(3))
                .filter(|v| !v.is_empty() && *v != b"0")
                .map(rawurldecode);
            // add the path if any
            let package_name = [part(2), part(4)].concat();

            check_package_path(&package_name)?;
            dependencies.push(Requirement {
                options: PackageRequireOptions::new(
                    package_name,
                    version.as_deref(),
                    None,
                    None,
                    false,
                ),
                is_lazy: part(0).starts_with(b"import("),
            });
        }

        Ok(dependencies)
    }

    /// `makeImportsBare($content, $dependencies, $extraFiles, $type,
    /// $sourceFilePath, $useEsm)`: in a raw file (`use_esm` false) the
    /// relative imports are extra files.
    fn make_imports_bare(
        content: &[u8],
        dependencies: &mut Vec<Vec<u8>>,
        extra_files: &mut ExtraFiles,
        r#type: ImportMapType,
        source_file_path: &[u8],
        use_esm: bool,
    ) -> Result<Vec<u8>> {
        if r#type == ImportMapType::Js {
            let replaced = if use_esm {
                preg_replace_callback(
                    pattern(&IMPORT_PATTERN)?,
                    content,
                    |subject: &[u8], groups: &Groups| {
                        let part = |n: usize| group(subject, groups, n).unwrap_or_default();
                        // add the path if any
                        let package_name = [part(2), part(4)].concat();
                        check_package_path(&package_name)?;
                        dependencies.push(package_name.clone());

                        // replace the "/npm/package@version/+esm" with "package@version"
                        let quoted = [b"\"".as_slice(), &package_name, b"\""].concat();
                        Ok(str_replace(part(1), &quoted, part(0)))
                    },
                )
                .map_err(|e| Error::new(Class::PhpRuntime, e.0))??
            } else {
                for import in JavaScriptImportScanner::scan(content) {
                    if import.text.starts_with(b"./") || import.text.starts_with(b"../") {
                        extra_files.add(
                            resolve_relative_package_path(source_file_path, import.text)?,
                            import.is_dynamic,
                        );
                    }
                }
                content.to_vec()
            };

            // source maps are not also downloaded - so remove the sourceMappingURL
            // remove the final one only (in case sourceMappingURL is used in the code)
            let needle = b"//# sourceMappingURL=";
            let Some(last_pos) = replaced
                .windows(needle.len())
                .rposition(|window| window == needle)
            else {
                return Ok(replaced);
            };
            let tail = pattern(&JS_SOURCE_MAP)?
                .replace(&replaced[last_pos..], b"")
                .map_err(|e| Error::new(Class::PhpRuntime, e.0))?;
            return Ok([&replaced[..last_pos], tail.as_slice()].concat());
        }

        for groups in preg_match_all(pattern(&CSS_URL_PATTERN)?, content)? {
            let path = asset_url(content, &groups).path;
            if path.starts_with(b"data:") {
                continue;
            }

            if path.starts_with(b"http://") || path.starts_with(b"https://") {
                continue;
            }

            let source_file_path = [b"/".as_slice(), source_file_path].concat();
            let directory = php2rs_compatibility_tools::value::path::dirname(&source_file_path);
            extra_files.add(Path::join(&[&directory, path])?, false);
        }

        pattern(&CSS_SOURCE_MAP)?
            .replace(content, b"")
            .map_err(|e| Error::new(Class::PhpRuntime, e.0))
    }

    /// `resolveUrlPattern($packageName, $path, $type, $useEsm)`.
    fn resolve_url_pattern(
        package_name: &[u8],
        path: &[u8],
        r#type: Option<ImportMapType>,
        use_esm: bool,
    ) -> &'static str {
        // The URL for the es-module-shims polyfill package uses the CSS pattern to
        // prevent a syntax error in the browser console, so check the package name
        // as part of the condition.
        if !use_esm
            || package_name == ES_MODULE_SHIMS
            || path.ends_with(b".css")
            || r#type == Some(ImportMapType::Css)
        {
            return URL_PATTERN_DIST_CSS;
        }

        URL_PATTERN_DIST
    }

    /// The version request of each package not resolved yet.
    fn request_versions(
        &self,
        packages_to_require: Vec<Requirement>,
        resolved_packages: &[(Vec<u8>, ResolvedImportMapPackage)],
    ) -> Result<Vec<RequiredPackage>> {
        let mut required_packages = Vec::new();
        for Requirement { options, is_lazy } in packages_to_require {
            let package_specifier = trim_slashes(&options.package_module_specifier);

            // avoid resolving the same package twice
            if resolved_packages
                .iter()
                .any(|(key, _)| key == package_specifier)
            {
                continue;
            }

            let (package_name, file_path) =
                ImportMapEntry::split_package_name_and_file_path(package_specifier);

            if !options.use_esm && file_path.is_empty() {
                // relative imports inside the raw file are resolved against its directory, which is unknown
                // as long as jsDelivr is the one picking the file from the package "main" entry
                let name = s(&package_name);
                return Err(Error::new(
                    Class::Runtime,
                    format!(
                        "The package \"{name}\" must be required with the path to the file to download, e.g. \"{name}/dist/index.js\", when the jsDelivr ESM build is not used."
                    ),
                ));
            }

            let mut version_url = url(URL_PATTERN_VERSION, &[&package_name]);
            if let Some(constraint) = &options.version_constraint {
                version_url.extend_from_slice(b"?specifier=");
                version_url.extend_from_slice(&php2rs_compatibility_tools::value::url::urlencode(
                    constraint,
                ));
            }
            let response = self.get(&version_url)?;
            required_packages.push(RequiredPackage {
                options,
                is_lazy,
                response,
                package_name,
                file_path,
                version: None,
            });
        }
        Ok(required_packages)
    }

    /// One pass of `resolvePackages()`: requests, then reads, the
    /// packages to require; the packages their contents and CSS
    /// entrypoints add.
    #[expect(clippy::too_many_lines, reason = "upstream's loop body")]
    fn resolve_pass(
        &self,
        packages_to_require: Vec<Requirement>,
        resolved_packages: &mut Vec<(Vec<u8>, ResolvedImportMapPackage)>,
    ) -> Result<Vec<Requirement>> {
        // request the version of each package
        let mut required_packages =
            self.request_versions(packages_to_require, resolved_packages)?;

        // use the version of each package to request the contents
        let mut find_version_errors = Vec::new();
        let mut entrypoint_responses: Vec<(Vec<u8>, Response, Vec<u8>)> = Vec::new();
        for required in &mut required_packages {
            let status = required.response.get_status_code()?;
            if status != 200 {
                if status != 404 || !required.is_lazy {
                    find_version_errors.push((
                        required.package_name.clone(),
                        Arc::clone(&required.response),
                    ));
                }
                continue;
            }

            let answer = required.response.to_array(true)?;
            let version = match get(&answer, "version") {
                None | Some(Value::Null) => {
                    return Err(Error::new(
                        Class::Runtime,
                        format!(
                            "Unable to find the latest version for package \"{}\" - try specifying the version manually.",
                            s(&required.package_name)
                        ),
                    ));
                }
                Some(version) => text(version),
            };

            let pattern = Self::resolve_url_pattern(
                &required.package_name,
                &required.file_path,
                None,
                required.options.use_esm,
            );
            required.response = self.get(&url(
                pattern,
                &[&required.package_name, &version, &required.file_path],
            ))?;
            required.version = Some(version.clone());

            if required.file_path.is_empty() {
                let response = self.get(&url(
                    URL_PATTERN_ENTRYPOINT,
                    &[&required.package_name, &version],
                ))?;
                match entrypoint_responses
                    .iter_mut()
                    .find(|(name, _, _)| *name == required.package_name)
                {
                    Some(slot) => *slot = (required.package_name.clone(), response, version),
                    None => entrypoint_responses.push((
                        required.package_name.clone(),
                        response,
                        version,
                    )),
                }
            }
        }

        throw_first_error(&find_version_errors, |status, packages| {
            format!(
                "Error {status} finding version from jsDelivr for the following packages: \"{packages}\". Check your package names. Response: "
            )
        })?;

        // process the contents of each package & add the resolved package
        let mut next_packages: Vec<(Vec<u8>, Requirement)> = Vec::new();
        let mut get_content_errors = Vec::new();
        for required in required_packages {
            // upstream removes the lazy packages that have no version
            let Some(version) = required.version else {
                continue;
            };
            let is_lazy = required.is_lazy;
            let status = required.response.get_status_code()?;
            if status != 200 {
                // the package works without the modules that it imports
                // lazily and that jsDelivr cannot find (404), build (500),
                // or that are too big for it (403)
                if !is_lazy || !matches!(status, 403 | 404 | 500) {
                    get_content_errors.push((
                        required.options.package_module_specifier.clone(),
                        Arc::clone(&required.response),
                    ));
                }
                continue;
            }

            let headers = required.response.get_headers(true)?;
            let content_type = match get(&headers, "content-type") {
                Some(Value::Array(values)) => values.values().next().map_or_default(text),
                _ => Vec::new(),
            };
            let r#type = if content_type.starts_with(b"text/css") {
                ImportMapType::Css
            } else {
                ImportMapType::Js
            };
            let key = required.options.package_module_specifier.clone();
            let resolved = ResolvedImportMapPackage::new(required.options, version, r#type);
            match resolved_packages.iter_mut().find(|(name, _)| *name == key) {
                Some(slot) => slot.1 = resolved,
                None => resolved_packages.push((key, resolved)),
            }

            let content = required.response.get_content(true)?;
            for mut dependency in Self::fetch_package_requirements_from_imports(content.as_bytes())?
            {
                dependency.is_lazy |= is_lazy;
                let id = [
                    dependency.options.package_module_specifier.as_slice(),
                    b"@",
                    dependency
                        .options
                        .version_constraint
                        .as_deref()
                        .unwrap_or_default(),
                ]
                .concat();

                // many modules can import the same one
                match next_packages.iter_mut().find(|(name, _)| *name == id) {
                    Some(_) if dependency.is_lazy => {}
                    Some((_, slot)) => *slot = dependency,
                    None => next_packages.push((id, dependency)),
                }
            }
        }

        throw_first_error(&get_content_errors, |status, packages| {
            format!(
                "Error {status} requiring packages from jsDelivr for \"{packages}\". Check your package names. Response: "
            )
        })?;

        // process any pending CSS entrypoints
        Ok(next_packages
            .into_iter()
            .map(|(_, requirement)| requirement)
            .chain(
                Self::css_entrypoint_packages(entrypoint_responses)?
                    .into_iter()
                    .map(|options| Requirement {
                        options,
                        is_lazy: false,
                    }),
            )
            .collect())
    }

    /// The CSS entrypoint of each package without a path, when jsDelivr
    /// did not guess it.
    fn css_entrypoint_packages(
        entrypoint_responses: Vec<(Vec<u8>, Response, Vec<u8>)>,
    ) -> Result<Vec<PackageRequireOptions>> {
        let mut next_packages = Vec::new();
        let mut entrypoint_errors = Vec::new();
        for (package, css_entrypoint_response, version) in entrypoint_responses {
            if css_entrypoint_response.get_status_code()? != 200 {
                entrypoint_errors.push((package, css_entrypoint_response));
                continue;
            }

            let answer = css_entrypoint_response.to_array(true)?;
            let css = match get(&answer, "entrypoints") {
                Some(Value::Array(entrypoints)) => match get(entrypoints, "css") {
                    Some(Value::Array(css)) => css.clone(),
                    _ => PhpArray::new(),
                },
                _ => PhpArray::new(),
            };
            let css_file = get(&css, "file").filter(|file| !matches!(file, Value::Null));
            let guessed = get(&css, "guessed")
                .filter(|guessed| !matches!(guessed, Value::Null))
                .is_none_or(Value::is_truthy);

            let Some(css_file) = css_file.filter(|file| file.is_truthy()) else {
                continue;
            };
            if guessed {
                continue;
            }

            next_packages.push(PackageRequireOptions::new(
                [package.as_slice(), &text(css_file)].concat(),
                Some(&version),
                None,
                None,
                false,
            ));
        }

        throw_first_error(&entrypoint_errors, |status, packages| {
            format!("Error {status} checking for a CSS entrypoint for \"{packages}\". Response: ")
        })?;

        Ok(next_packages)
    }

    /// Requests the files that are not in `requested`, and adds them there.
    fn request_extra_files(
        &self,
        package: &[u8],
        package_name: &[u8],
        version: &[u8],
        extra_files: ExtraFiles,
        requested: &mut RequestedFiles,
    ) -> Result<Vec<ExtraFileRequest>> {
        extra_files
            .0
            .into_iter()
            .filter(|(file, _)| requested.insert((package.to_vec(), file.clone())))
            .map(|(extra_file, is_lazy)| {
                let url = url(URL_PATTERN_DIST_CSS, &[package_name, version, &extra_file]);
                Ok(ExtraFileRequest {
                    response: self.get(&url)?,
                    extra_file,
                    package_name: package_name.to_vec(),
                    version: version.to_vec(),
                    is_lazy,
                })
            })
            .collect()
    }

    /// One pass of the extra files of `downloadPackages()`: their
    /// contents into `contents`; the files the CSS and JavaScript ones
    /// refer to.
    fn download_extra_files(
        &self,
        package_file_responses: Vec<(Vec<u8>, Vec<ExtraFileRequest>)>,
        contents: &mut [(Vec<u8>, DownloadedPackage)],
        extra_file_errors: &mut Vec<(Vec<u8>, Response)>,
        requested: &mut RequestedFiles,
    ) -> Result<Vec<(Vec<u8>, Vec<ExtraFileRequest>)>> {
        let mut extra_file_responses: Vec<(Vec<u8>, Vec<ExtraFileRequest>)> = Vec::new();
        for (package, responses) in package_file_responses {
            for request in responses {
                let status = request.response.get_status_code()?;
                if status != 200 {
                    // the package works without the missing files that it
                    // imports lazily
                    if !request.is_lazy || status != 404 {
                        extra_file_errors.push((package.clone(), request.response));
                    }
                    continue;
                }

                let mut extra_files = ExtraFiles::default();

                let mut content = request.response.get_content(true)?.as_bytes().to_vec();
                // only rewrite what can carry imports: an extra file can also be a font, an image or a source map
                let r#type = if request.extra_file.ends_with(b".css") {
                    Some(ImportMapType::Css)
                } else if request.extra_file.ends_with(b".js")
                    || request.extra_file.ends_with(b".mjs")
                {
                    Some(ImportMapType::Js)
                } else {
                    None
                };
                if let Some(r#type) = r#type {
                    content = Self::make_imports_bare(
                        &content,
                        &mut Vec::new(),
                        &mut extra_files,
                        r#type,
                        &request.extra_file,
                        false,
                    )?;
                }
                if let Some((_, downloaded)) =
                    contents.iter_mut().find(|(name, _)| *name == package)
                {
                    match downloaded
                        .extra_files
                        .iter_mut()
                        .find(|(name, _)| *name == request.extra_file)
                    {
                        Some(slot) => slot.1 = content,
                        None => downloaded
                            .extra_files
                            .push((request.extra_file.clone(), content)),
                    }
                }

                for (_, is_lazy) in &mut extra_files.0 {
                    *is_lazy |= request.is_lazy;
                }
                let requests = self.request_extra_files(
                    &package,
                    &request.package_name,
                    &request.version,
                    extra_files,
                    requested,
                )?;
                if !requests.is_empty() {
                    match extra_file_responses
                        .iter_mut()
                        .find(|(name, _)| *name == package)
                    {
                        Some(slot) => slot.1.extend(requests),
                        None => extra_file_responses.push((package.clone(), requests)),
                    }
                }
            }
        }
        Ok(extra_file_responses)
    }
}

/// `resolveRelativePackagePath($sourceFilePath, $path)`: without the
/// query and the fragment.
fn resolve_relative_package_path(source_file_path: &[u8], path: &[u8]) -> Result<Vec<u8>> {
    let end = path
        .iter()
        .position(|c| matches!(c, b'?' | b'#'))
        .unwrap_or(path.len());
    let source_file_path = [b"/".as_slice(), source_file_path].concat();
    let directory = php2rs_compatibility_tools::value::path::dirname(&source_file_path);
    // Path::join() gives a canonical path
    Ok(Path::join(&[&directory, &path[..end]])?)
}

/// `checkPackagePath($packageName)`:
/// `{(?:^|/)\.\.?(?:/|$)}` is no package.
fn check_package_path(package_name: &[u8]) -> Result<()> {
    if package_name
        .split(|&c| c == b'/')
        .any(|segment| matches!(segment, b"." | b".."))
    {
        return Err(Error::new(
            Class::Runtime,
            format!(
                "Invalid import \"{}\": \".\" and \"..\" path segments are not allowed.",
                s(package_name)
            ),
        ));
    }
    Ok(())
}

/// `trim($specifier, '/')`.
fn trim_slashes(mut text: &[u8]) -> &[u8] {
    while let Some(rest) = text.strip_prefix(b"/") {
        text = rest;
    }
    while let Some(rest) = text.strip_suffix(b"/") {
        text = rest;
    }
    text
}

/// `str_replace($search, $replace, $subject)`.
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

impl PackageResolverInterface for JsDelivrEsmResolver {
    fn resolve_packages(
        &self,
        packages_to_require: &[PackageRequireOptions],
    ) -> Result<Vec<ResolvedImportMapPackage>> {
        let mut resolved_packages = Vec::new();
        let mut packages_to_require: Vec<Requirement> = packages_to_require
            .iter()
            .map(|options| Requirement {
                options: options.clone(),
                is_lazy: false,
            })
            .collect();

        // `goto resolve_packages` while the contents add packages
        while !packages_to_require.is_empty() {
            packages_to_require = self.resolve_pass(packages_to_require, &mut resolved_packages)?;
        }

        Ok(resolved_packages
            .into_iter()
            .map(|(_, package)| package)
            .collect())
    }

    fn download_packages(
        &self,
        import_map_entries: &[(Vec<u8>, ImportMapEntry)],
        progress_callback: Option<ProgressCallback<'_>>,
    ) -> Result<Vec<(Vec<u8>, DownloadedPackage)>> {
        let mut responses: Vec<(Vec<u8>, Response, &ImportMapEntry)> = Vec::new();
        for (package, entry) in import_map_entries {
            if !entry.is_remote_package() {
                return Err(Error::new(
                    Class::InvalidArgument,
                    format!(
                        "The entry \"{}\" is not a remote package.",
                        s(&entry.import_name)
                    ),
                ));
            }

            let pattern = Self::resolve_url_pattern(
                &entry.get_package_name(),
                &entry.get_package_path_string(),
                Some(entry.r#type),
                entry.use_esm,
            );
            let url = url(
                pattern,
                &[
                    &entry.get_package_name(),
                    entry.version.as_deref().unwrap_or_default(),
                    &entry.get_package_path_string(),
                ],
            );

            let response = self.get(&url)?;
            match responses.iter_mut().find(|(name, _, _)| name == package) {
                Some(slot) => *slot = (package.clone(), response, entry),
                None => responses.push((package.clone(), response, entry)),
            }
        }

        let total = responses.len();
        let mut errors = Vec::new();
        let mut contents: Vec<(Vec<u8>, DownloadedPackage)> = Vec::new();
        let mut extra_file_responses: Vec<(Vec<u8>, Vec<ExtraFileRequest>)> = Vec::new();
        let mut requested = RequestedFiles::new();
        // each response is dropped when its package is done: the contents of
        // all of them do not stay in memory
        for (package, response, entry) in responses {
            if response.get_status_code()? != 200 {
                errors.push((package, response));
                continue;
            }

            if let Some(callback) = progress_callback {
                callback(&package, "started", response.as_ref(), total);
            }

            let mut dependencies = Vec::new();
            let mut extra_files = ExtraFiles::default();
            let content = Self::make_imports_bare(
                response.get_content(true)?.as_bytes(),
                &mut dependencies,
                &mut extra_files,
                entry.r#type,
                &entry.get_package_path_string(),
                entry.use_esm,
            )?;
            contents.push((
                package.clone(),
                DownloadedPackage {
                    content,
                    dependencies,
                    extra_files: Vec::new(),
                },
            ));

            let package_path = entry.get_package_path_string();
            if !package_path.is_empty() {
                requested.insert((package.clone(), package_path));
            }
            let requests = self.request_extra_files(
                &package,
                &entry.get_package_name(),
                entry.version.as_deref().unwrap_or_default(),
                extra_files,
                &mut requested,
            )?;
            if !requests.is_empty() {
                extra_file_responses.push((package.clone(), requests));
            }

            if let Some(callback) = progress_callback {
                callback(&package, "finished", response.as_ref(), total);
            }
        }

        throw_first_error(&errors, |status, packages| {
            format!(
                "Error {status} downloading packages from jsDelivr for \"{packages}\". Check your package names. Response: "
            )
        })?;

        let mut extra_file_errors = Vec::new();
        // `goto download_extra_files` while the files refer to more files
        while !extra_file_responses.is_empty() {
            extra_file_responses = self.download_extra_files(
                extra_file_responses,
                &mut contents,
                &mut extra_file_errors,
                &mut requested,
            )?;
        }

        throw_first_error(&extra_file_errors, |status, packages| {
            format!(
                "Error {status} downloading extra imported files from jsDelivr for \"{packages}\". Response: "
            )
        })?;

        Ok(contents)
    }
}
