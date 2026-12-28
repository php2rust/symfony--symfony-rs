//! Port of Symfony\Component\AssetMapper\AssetMapperRepository.php: finds
//! assets in the mapped directories.
//!
//! The directories are `(path, namespace)` pairs in configuration order
//! (upstream's `path => namespace` array). `all()` walks each directory
//! as `RecursiveIteratorIterator(RecursiveDirectoryIterator)` does:
//! entries in the order the system lists them, directories entered unless
//! they are symbolic links, files only.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper AssetMapperRepository.php

use std::sync::OnceLock;

use php2rs_compatibility_tools::regex::Pcre;
use symfony_filesystem::Filesystem;
use symfony_finder::fs;

use crate::exception::{Class, Error, Result};

/// `class AssetMapperRepository`.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's two constructor flags"
)]
pub struct AssetMapperRepository {
    paths: Vec<(Vec<u8>, Vec<u8>)>,
    project_root_dir: Vec<u8>,
    /// The patterns and their compiled form (`None`: `preg_match()`
    /// fails, which never excludes).
    excluded_path_patterns: Vec<Option<Pcre>>,
    exclude_dot_files: bool,
    debug: bool,
    absolute_paths: OnceLock<Vec<(Vec<u8>, Vec<u8>)>>,
}

/// The constructor's optional arguments.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's two constructor flags"
)]
pub struct RepositoryOptions {
    /// `$excludedPathPatterns`: delimited `preg_match()` patterns.
    pub excluded_path_patterns: Vec<Vec<u8>>,
    /// `$excludeDotFiles` (default true).
    pub exclude_dot_files: bool,
    /// `$debug` (default true): a missing directory is an error.
    pub debug: bool,
}

impl Default for RepositoryOptions {
    fn default() -> Self {
        Self {
            excluded_path_patterns: Vec::new(),
            exclude_dot_files: true,
            debug: true,
        }
    }
}

/// Inserts as a PHP array assignment does: an existing key keeps its
/// place and takes the new value.
fn insert(map: &mut Vec<(Vec<u8>, Vec<u8>)>, key: Vec<u8>, value: Vec<u8>) {
    match map.iter_mut().find(|(k, _)| *k == key) {
        Some(entry) => entry.1 = value,
        None => map.push((key, value)),
    }
}

fn concat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

fn rtrim_slash(s: &[u8]) -> &[u8] {
    let end = s.iter().rposition(|&c| c != b'/').map_or(0, |i| i + 1);
    &s[..end]
}

/// `ltrim($s, '/\\')`.
fn ltrim_slashes(s: &[u8]) -> &[u8] {
    let start = s
        .iter()
        .position(|&c| c != b'/' && c != b'\\')
        .unwrap_or(s.len());
    &s[start..]
}

impl AssetMapperRepository {
    /// `new AssetMapperRepository($paths, $projectRootDir)` with the
    /// default options.
    pub fn new(paths: Vec<(Vec<u8>, Vec<u8>)>, project_root_dir: impl Into<Vec<u8>>) -> Self {
        Self::with_options(paths, project_root_dir, RepositoryOptions::default())
    }

    /// `new AssetMapperRepository($paths, $projectRootDir,
    /// $excludedPathPatterns, $excludeDotFiles, $debug)`.
    pub fn with_options(
        paths: Vec<(Vec<u8>, Vec<u8>)>,
        project_root_dir: impl Into<Vec<u8>>,
        options: RepositoryOptions,
    ) -> Self {
        Self {
            paths,
            project_root_dir: project_root_dir.into(),
            excluded_path_patterns: options
                .excluded_path_patterns
                .into_iter()
                .map(|p| Pcre::new(&p).ok())
                .collect(),
            exclude_dot_files: options.exclude_dot_files,
            debug: options.debug,
            absolute_paths: OnceLock::new(),
        }
    }

    /// `find($logicalPath)`: the real path of the file the logical path
    /// names, if it is mapped and not excluded.
    pub fn find(&self, logical_path: &[u8]) -> Result<Option<Vec<u8>>> {
        for (path, namespace) in self.get_directories()? {
            // with a namespace, only files in that namespace
            let local_logical_path = if namespace.is_empty() {
                logical_path
            } else {
                let prefix = concat(&[rtrim_slash(namespace), b"/"]);
                if !logical_path.starts_with(&prefix) {
                    continue;
                }
                logical_path.get(namespace.len() + 1..).unwrap_or_default()
            };
            let file = concat(&[rtrim_slash(path), b"/", local_logical_path]);
            if fs::is_file(&file) && !self.is_excluded(&file) {
                return Ok(Some(fs::realpath(&file).unwrap_or_default()));
            }
        }
        Ok(None)
    }

    /// `findLogicalPath($filesystemPath)`: the logical path of a mapped
    /// file.
    pub fn find_logical_path(&self, filesystem_path: &[u8]) -> Result<Option<Vec<u8>>> {
        if !fs::is_file(filesystem_path) {
            return Ok(None);
        }
        let filesystem_path = fs::realpath(filesystem_path).unwrap_or_default();
        if self.is_excluded(&filesystem_path) {
            return Ok(None);
        }
        for (path, namespace) in self.get_directories()? {
            if !filesystem_path.starts_with(&concat(&[path, b"/"])) {
                continue;
            }
            let mut logical_path = filesystem_path[path.len()..].to_vec();
            if !namespace.is_empty() {
                logical_path = concat(&[namespace, b"/", ltrim_slashes(&logical_path)]);
            }
            return Ok(Some(normalize_logical_path(&logical_path)));
        }
        Ok(None)
    }

    /// `all()`: logical path => file path, for every mapped file (PHP
    /// files left out).
    pub fn all(&self) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
        let mut paths = Vec::new();
        for (path, namespace) in self.get_directories()? {
            let mut files = Vec::new();
            walk(path, b"", &mut files);
            for (pathname, sub_path_name) in files {
                if self.is_excluded(&pathname) {
                    continue;
                }
                // avoid potentially exposing PHP files
                if php2rs_compatibility_tools::value::path::pathinfo_extension(&pathname) == b"php"
                {
                    continue;
                }
                let prefix = if namespace.is_empty() {
                    Vec::new()
                } else {
                    concat(&[rtrim_slash(namespace), b"/"])
                };
                let logical_path = normalize_logical_path(&concat(&[&prefix, &sub_path_name]));
                insert(&mut paths, logical_path, pathname);
            }
        }
        Ok(paths)
    }

    /// `allDirectories()`: real path => namespace.
    pub fn all_directories(&self) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
        Ok(self.get_directories()?.clone())
    }

    fn get_directories(&self) -> Result<&Vec<(Vec<u8>, Vec<u8>)>> {
        if let Some(paths) = self.absolute_paths.get() {
            return Ok(paths);
        }
        let filesystem = Filesystem::new();
        let mut absolute_paths = Vec::new();
        for (path, namespace) in &self.paths {
            if filesystem.is_absolute_path(path) {
                if !fs::file_exists(path) && self.debug {
                    // upstream has set the property already: a retry
                    // sees the directories found so far
                    let _ = self.absolute_paths.set(absolute_paths);
                    return Err(missing_directory(path));
                }
                insert(
                    &mut absolute_paths,
                    fs::realpath(path).unwrap_or_default(),
                    namespace.clone(),
                );
                continue;
            }
            let in_root = concat(&[&self.project_root_dir, b"/", path]);
            if fs::file_exists(&in_root) {
                insert(
                    &mut absolute_paths,
                    fs::realpath(&in_root).unwrap_or_default(),
                    namespace.clone(),
                );
                continue;
            }
            if self.debug {
                let _ = self.absolute_paths.set(absolute_paths);
                return Err(missing_directory(path));
            }
        }
        Ok(self.absolute_paths.get_or_init(|| absolute_paths))
    }

    fn is_excluded(&self, filesystem_path: &[u8]) -> bool {
        // normalize Windows slashes and remove trailing slashes
        let normalized: Vec<u8> = filesystem_path
            .iter()
            .map(|&c| if c == b'\\' { b'/' } else { c })
            .collect();
        let normalized = rtrim_slash(&normalized);
        for pattern in self.excluded_path_patterns.iter().flatten() {
            if pattern.is_match(normalized).unwrap_or(false) {
                return true;
            }
        }
        self.exclude_dot_files
            && php2rs_compatibility_tools::value::path::basename(normalized).starts_with(b".")
    }
}

fn missing_directory(path: &[u8]) -> Error {
    Error::new(
        Class::InvalidArgument,
        concat(&[
            b"The asset mapper directory \"",
            path,
            b"\" does not exist.",
        ]),
    )
}

/// `normalizeLogicalPath()`: forward slashes, no leading slash.
fn normalize_logical_path(logical_path: &[u8]) -> Vec<u8> {
    let normalized: Vec<u8> = logical_path
        .iter()
        .map(|&c| if c == b'\\' { b'/' } else { c })
        .collect();
    ltrim_slashes(&normalized).to_vec()
}

/// The files under `dir` as (pathname, sub path name), the way
/// `RecursiveIteratorIterator(new RecursiveDirectoryIterator($dir))`
/// yields them, keeping those whose `isFile()` is true.
fn walk(dir: &[u8], sub: &[u8], out: &mut Vec<(Vec<u8>, Vec<u8>)>) {
    let Ok(names) = fs::read_dir(dir) else {
        return;
    };
    for name in names {
        let pathname = concat(&[dir, b"/", &name]);
        let sub_path_name = if sub.is_empty() {
            name
        } else {
            concat(&[sub, b"/", &name])
        };
        if !fs::is_link(&pathname) && fs::is_dir(&pathname) {
            walk(&pathname, &sub_path_name, out);
        } else if fs::is_file(&pathname) {
            out.push((pathname, sub_path_name));
        }
    }
}
