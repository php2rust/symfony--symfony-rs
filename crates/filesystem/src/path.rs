//! Port of Symfony\Component\Filesystem\Path.php: the methods
//! `Filesystem::dumpFile()` needs to follow a relative symbolic link
//! (`makeAbsolute()`, `canonicalize()`, `isAbsolute()`), the ones they
//! share (`normalize()`, `getRoot()`, `getHomeDirectory()`),
//! `join()` and `makeRelative()` (symfony/asset-mapper), and the
//! extension, directory and base-path helpers.
//!
//! Paths are bytes. On Windows the branches upstream takes when
//! `DIRECTORY_SEPARATOR` is `\` are taken: `normalize()` replaces
//! backslashes, and `\` and `C:` are roots.
//!
//! The environment (`getenv('HOME')`, `HOMEDRIVE`, `HOMEPATH`) is read
//! through an [`Env`]: the process's by default, or given, because Rust
//! cannot change its own environment safely (upstream's tests use
//! `putenv()`). Upstream's buffer of canonical paths is a cache only and
//! is not ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/filesystem Path.php

use php2rs_compatibility_tools::value::path::is_separator;

use crate::{Class, Error, php};

/// The variables `getHomeDirectory()` reads; `None` is `getenv()`'s false.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Env {
    pub home: Option<Vec<u8>>,
    pub homedrive: Option<Vec<u8>>,
    pub homepath: Option<Vec<u8>>,
}

impl Env {
    /// The process environment.
    pub fn process() -> Self {
        let get = |name: &str| std::env::var_os(name).map(php::os_bytes);
        Self {
            home: get("HOME"),
            homedrive: get("HOMEDRIVE"),
            homepath: get("HOMEPATH"),
        }
    }
}

/// PHP's truthiness of a `getenv()` result: false, `""` and `"0"` are
/// false.
fn truthy(value: Option<&[u8]>) -> bool {
    value.is_some_and(|v| !v.is_empty() && v != b"0")
}

/// `Path`: static methods only.
pub struct Path;

impl Path {
    /// `canonicalize($path)`, with the process environment for `~`.
    pub fn canonicalize(path: &[u8]) -> Result<Vec<u8>, Error> {
        Self::canonicalize_in(path, &Env::process())
    }

    /// `canonicalize($path)` with `env` for `~`: `.` and empty segments
    /// removed, `..` collapsed (and dropped above a root), `~` replaced
    /// by the home directory, the scheme kept.
    pub fn canonicalize_in(path: &[u8], env: &Env) -> Result<Vec<u8>, Error> {
        if path.is_empty() {
            return Ok(Vec::new());
        }
        let mut path = path.to_vec();
        if path[0] == b'~' {
            let mut home = Self::get_home_directory_in(env)?;
            home.extend_from_slice(&path[1..]);
            path = home;
        }
        let path = Self::normalize(&path);
        let (root, rest) = split(&path);
        let parts = find_canonical_parts(&root, &rest);
        let mut out = root;
        out.extend_from_slice(&parts.join(&b'/'));
        Ok(out)
    }

    /// `normalize($path)`: `\` replaced by `/` on Windows, unchanged on
    /// other systems.
    pub fn normalize(path: &[u8]) -> Vec<u8> {
        path.iter()
            .map(|&c| if is_separator(c) { b'/' } else { c })
            .collect()
    }

    /// `getHomeDirectory()` from the process environment.
    pub fn get_home_directory() -> Result<Vec<u8>, Error> {
        Self::get_home_directory_in(&Env::process())
    }

    /// `getHomeDirectory()`: `HOME`, else `HOMEDRIVE` + `HOMEPATH`,
    /// canonicalized; a `RuntimeException` when neither is set.
    pub fn get_home_directory_in(env: &Env) -> Result<Vec<u8>, Error> {
        if truthy(env.home.as_deref()) {
            let home = env.home.clone().unwrap_or_default();
            return Self::canonicalize_in(&home, env);
        }
        if truthy(env.homedrive.as_deref()) && truthy(env.homepath.as_deref()) {
            let mut home = env.homedrive.clone().unwrap_or_default();
            home.extend_from_slice(env.homepath.as_deref().unwrap_or_default());
            return Self::canonicalize_in(&home, env);
        }
        Err(Error::new(
            Class::Runtime,
            "Cannot find the home directory path: Your environment or operating system isn't supported.",
        ))
    }

    /// `getRoot($path)`: the scheme and `/` (`C:/` for a drive on
    /// Windows), or `""` for a relative path.
    pub fn get_root(path: &[u8]) -> Vec<u8> {
        if path.is_empty() {
            return Vec::new();
        }
        let (scheme, rest) = split_scheme(path);
        if rest.first().is_some_and(|&c| is_separator(c)) {
            return [scheme, b"/"].concat();
        }
        if starts_with_drive_root(rest) {
            return [scheme, &rest[..2], b"/"].concat();
        }
        Vec::new()
    }

    /// `isAbsolute($path)`: starts with `/` (or `\`, `C:/` or `C:\` on
    /// Windows, or is `C:` there) or with a scheme.
    pub fn is_absolute(path: &[u8]) -> bool {
        if path.is_empty() {
            return false;
        }
        !split_scheme(path).0.is_empty() || is_separator(path[0]) || starts_with_drive_root(path)
    }

    /// `isRelative($path)`.
    pub fn is_relative(path: &[u8]) -> bool {
        !Self::is_absolute(path)
    }

    /// `makeAbsolute($path, $basePath)` with the process environment.
    pub fn make_absolute(path: &[u8], base_path: &[u8]) -> Result<Vec<u8>, Error> {
        Self::make_absolute_in(path, base_path, &Env::process())
    }

    /// `makeAbsolute($path, $basePath)`: `path` canonicalized against an
    /// absolute base, or alone when it is absolute.
    pub fn make_absolute_in(path: &[u8], base_path: &[u8], env: &Env) -> Result<Vec<u8>, Error> {
        if base_path.is_empty() {
            return Err(Error::new(
                Class::InvalidArgument,
                "The base path must be a non-empty string. Got: \"\".",
            ));
        }
        if !Self::is_absolute(base_path) {
            let mut message = b"The base path \"".to_vec();
            message.extend_from_slice(base_path);
            message.extend_from_slice(b"\" is not an absolute path.");
            return Err(Error::new(Class::InvalidArgument, message));
        }
        if Self::is_absolute(path) {
            return Self::canonicalize_in(path, env);
        }
        let (scheme, base) = split_scheme(base_path);
        // rtrim($basePath, '/'.DIRECTORY_SEPARATOR)
        let end = base
            .iter()
            .rposition(|&c| !is_separator(c))
            .map_or(0, |i| i + 1);
        let mut joined = base[..end].to_vec();
        joined.push(b'/');
        joined.extend_from_slice(path);
        let mut out = scheme.to_vec();
        out.extend_from_slice(&Self::canonicalize_in(&joined, env)?);
        Ok(out)
    }

    /// `makeRelative($path, $basePath)` with the process environment.
    pub fn make_relative(path: &[u8], base_path: &[u8]) -> Result<Vec<u8>, Error> {
        Self::make_relative_in(path, base_path, &Env::process())
    }

    /// `makeRelative($path, $basePath)`: `path` relative to `base_path`,
    /// both canonicalized first.
    pub fn make_relative_in(path: &[u8], base_path: &[u8], env: &Env) -> Result<Vec<u8>, Error> {
        let path = Self::canonicalize_in(path, env)?;
        let base_path = Self::canonicalize_in(base_path, env)?;
        let (root, mut relative_path) = split(&path);
        let (base_root, relative_base_path) = split(&base_path);

        // The base path is absolute and the path relative: the path is
        // taken as relative to the base path already.
        if root.is_empty() && !base_root.is_empty() {
            if relative_base_path.is_empty() {
                // The base path is the root: leading "../" and "./"
                // segments are removed (not a leading dot of a name).
                loop {
                    if relative_path.starts_with(b"../") {
                        relative_path.drain(..3);
                    } else if relative_path.starts_with(b"./") {
                        relative_path.drain(..2);
                    } else {
                        break;
                    }
                }
                if relative_path == b".." {
                    relative_path.clear();
                }
            }
            return Ok(relative_path);
        }

        if !root.is_empty() && base_root.is_empty() {
            let mut message = b"The absolute path \"".to_vec();
            message.extend_from_slice(&path);
            message.extend_from_slice(b"\" cannot be made relative to the relative path \"");
            message.extend_from_slice(&base_path);
            message.extend_from_slice(b"\". You should provide an absolute base path instead.");
            return Err(Error::new(Class::InvalidArgument, message));
        }

        if !base_root.is_empty() && !root.eq_ignore_ascii_case(&base_root) {
            let mut message = b"The path \"".to_vec();
            message.extend_from_slice(&path);
            message.extend_from_slice(b"\" cannot be made relative to \"");
            message.extend_from_slice(&base_path);
            message.extend_from_slice(b"\", because they have different roots (\"");
            message.extend_from_slice(&root);
            message.extend_from_slice(b"\" and \"");
            message.extend_from_slice(&base_root);
            message.extend_from_slice(b"\").");
            return Err(Error::new(Class::InvalidArgument, message));
        }

        if relative_base_path.is_empty() {
            return Ok(relative_path);
        }

        // As many "../" as base parts after the common prefix.
        let mut parts: Vec<Option<&[u8]>> = relative_path.split(|&c| c == b'/').map(Some).collect();
        let mut dot_dot_prefix = Vec::new();
        let mut matching = true;
        for (index, base_part) in relative_base_path.split(|&c| c == b'/').enumerate() {
            if matching && parts.get(index).copied().flatten() == Some(base_part) {
                parts[index] = None;
                continue;
            }
            matching = false;
            dot_dot_prefix.extend_from_slice(b"../");
        }
        let rest: Vec<&[u8]> = parts.into_iter().flatten().collect();
        dot_dot_prefix.extend_from_slice(&rest.join(&b'/'));
        let end = dot_dot_prefix
            .iter()
            .rposition(|&c| c != b'/')
            .map_or(0, |i| i + 1);
        dot_dot_prefix.truncate(end);
        Ok(dot_dot_prefix)
    }

    /// `join(...$paths)` with the process environment.
    pub fn join(paths: &[&[u8]]) -> Result<Vec<u8>, Error> {
        Self::join_in(paths, &Env::process())
    }

    /// `join(...$paths)`: the non-empty parts joined with one `/` and
    /// canonicalized; a part after a `scheme://` first part keeps its
    /// leading slashes.
    pub fn join_in(paths: &[&[u8]], env: &Env) -> Result<Vec<u8>, Error> {
        let mut final_path: Option<Vec<u8>> = None;
        let mut was_scheme = false;
        for &path in paths {
            if path.is_empty() {
                continue;
            }
            let Some(joined) = final_path.as_mut() else {
                final_path = Some(path.to_vec());
                was_scheme = find(path, b"://").is_some();
                continue;
            };
            if !joined.last().is_some_and(|&c| is_separator(c)) {
                joined.push(b'/');
            }
            if was_scheme {
                joined.extend_from_slice(path);
            } else {
                let start = path.iter().position(|&c| c != b'/').unwrap_or(path.len());
                joined.extend_from_slice(&path[start..]);
            }
            was_scheme = false;
        }
        match final_path {
            None => Ok(Vec::new()),
            Some(path) => Self::canonicalize_in(&path, env),
        }
    }
}

impl Path {
    /// `getDirectory($path)` with the process environment.
    ///
    /// # Errors
    ///
    /// A `RuntimeException` for a `~` path without a home directory.
    pub fn get_directory(path: &[u8]) -> Result<Vec<u8>, Error> {
        Self::get_directory_in(path, &Env::process())
    }

    /// `getDirectory($path)`: the canonical directory part, the root for
    /// a root, `""` for a relative path without `/`; the scheme kept.
    ///
    /// # Errors
    ///
    /// A `RuntimeException` for a `~` path without a home directory.
    pub fn get_directory_in(path: &[u8], env: &Env) -> Result<Vec<u8>, Error> {
        if path.is_empty() {
            return Ok(Vec::new());
        }
        let path = Self::canonicalize_in(path, env)?;
        let (scheme, path) = match find(&path, b"://") {
            Some(at) => (&path[..at + 3], &path[at + 3..]),
            None => (&path[..0], path.as_slice()),
        };
        let Some(at) = path.iter().rposition(|&c| c == b'/') else {
            return Ok(Vec::new());
        };
        let mut out = scheme.to_vec();
        if at == 0 {
            out.push(b'/');
        } else if at == 2 && path[0].is_ascii_alphabetic() && path[1] == b':' {
            out.extend_from_slice(&path[..3]);
        } else {
            out.extend_from_slice(&path[..at]);
        }
        Ok(out)
    }

    /// `getFilenameWithoutExtension($path, $extension)`: the file name
    /// without its last extension, or without `extension` (with or
    /// without its dot) and trailing dots.
    pub fn get_filename_without_extension(path: &[u8], extension: Option<&[u8]>) -> Vec<u8> {
        if path.is_empty() {
            return Vec::new();
        }
        let name = php2rs_compatibility_tools::value::path::basename(path);
        if let Some(extension) = extension {
            // an extension without its dot follows a dot
            let name = match name.strip_suffix(extension) {
                Some(stem)
                    if !stem.is_empty()
                        && (extension.starts_with(b".") || stem.ends_with(b".")) =>
                {
                    stem
                }
                _ => name,
            };
            let end = name.iter().rposition(|&c| c != b'.').map_or(0, |i| i + 1);
            return name[..end].to_vec();
        }
        // pathinfo($path, PATHINFO_FILENAME)
        match name.iter().rposition(|&c| c == b'.') {
            Some(at) => name[..at].to_vec(),
            None => name.to_vec(),
        }
    }

    /// `getExtension($path, $forceLowerCase)`: the extension without its
    /// dot (`pathinfo($path, PATHINFO_EXTENSION)`), lower-cased if asked.
    pub fn get_extension(path: &[u8], force_lower_case: bool) -> Vec<u8> {
        if path.is_empty() {
            return Vec::new();
        }
        let extension = php2rs_compatibility_tools::value::path::pathinfo_extension(path);
        if force_lower_case {
            to_lower(extension)
        } else {
            extension.to_vec()
        }
    }

    /// `hasExtension($path, $extensions, $ignoreCase)`: whether the path
    /// has an extension (`extensions` empty: upstream's `null` and `[]`),
    /// or one of `extensions` (with or without their leading dots).
    pub fn has_extension(path: &[u8], extensions: &[&[u8]], ignore_case: bool) -> bool {
        if path.is_empty() {
            return false;
        }
        let actual = Self::get_extension(path, ignore_case);
        if extensions.is_empty() {
            return !actual.is_empty();
        }
        extensions.iter().any(|&extension| {
            let extension = if ignore_case {
                to_lower(extension)
            } else {
                extension.to_vec()
            };
            let start = extension
                .iter()
                .position(|&c| c != b'.')
                .unwrap_or(extension.len());
            extension[start..] == actual[..]
        })
    }

    /// `changeExtension($path, $extension)`: the path with `extension`
    /// (with or without its dot) in place of its extension, or added.
    pub fn change_extension(path: &[u8], extension: &[u8]) -> Vec<u8> {
        if path.is_empty() {
            return Vec::new();
        }
        let actual = Self::get_extension(path, false);
        let start = extension
            .iter()
            .position(|&c| c != b'.')
            .unwrap_or(extension.len());
        let extension = &extension[start..];
        if path.ends_with(b"/") {
            return path.to_vec();
        }
        if actual.is_empty() {
            let mut out = path.to_vec();
            if !path.ends_with(b".") {
                out.push(b'.');
            }
            out.extend_from_slice(extension);
            return out;
        }
        let mut out = path[..path.len() - actual.len()].to_vec();
        out.extend_from_slice(extension);
        out
    }

    /// `isLocal($path)`: not empty and without a scheme.
    pub fn is_local(path: &[u8]) -> bool {
        !path.is_empty() && split_scheme(path).0.is_empty()
    }

    /// `getLongestCommonBasePath(...$paths)` with the process
    /// environment.
    ///
    /// # Errors
    ///
    /// A `RuntimeException` for a `~` path without a home directory.
    pub fn get_longest_common_base_path(paths: &[&[u8]]) -> Result<Option<Vec<u8>>, Error> {
        Self::get_longest_common_base_path_in(paths, &Env::process())
    }

    /// `getLongestCommonBasePath(...$paths)`: the longest canonical path
    /// all of `paths` are in, or `None` (upstream's `null`) when their
    /// roots differ. Upstream requires one path at least; none gives
    /// `""` here, as `canonicalize(reset([]))` of PHP's `false` would.
    ///
    /// # Errors
    ///
    /// A `RuntimeException` for a `~` path without a home directory.
    pub fn get_longest_common_base_path_in(
        paths: &[&[u8]],
        env: &Env,
    ) -> Result<Option<Vec<u8>>, Error> {
        let Some((first, rest)) = paths.split_first() else {
            return Ok(Some(Vec::new()));
        };
        let (bp_root, mut base_path) = split(&Self::canonicalize_in(first, env)?);
        for &path in rest {
            let (root, path) = split(&Self::canonicalize_in(path, env)?);
            if root != bp_root {
                return Ok(None);
            }
            let mut with_slash = path;
            with_slash.push(b'/');
            while !base_path.is_empty() {
                if base_path == b"." {
                    base_path.clear();
                    break;
                }
                let mut prefix = base_path.clone();
                prefix.push(b'/');
                if with_slash.starts_with(&prefix) {
                    break;
                }
                base_path = php2rs_compatibility_tools::value::path::dirname(&base_path);
            }
        }
        let mut out = bp_root;
        out.extend_from_slice(&base_path);
        Ok(Some(out))
    }

    /// `isBasePath($basePath, $ofPath)` with the process environment.
    ///
    /// # Errors
    ///
    /// A `RuntimeException` for a `~` path without a home directory.
    pub fn is_base_path(base_path: &[u8], of_path: &[u8]) -> Result<bool, Error> {
        Self::is_base_path_in(base_path, of_path, &Env::process())
    }

    /// `isBasePath($basePath, $ofPath)`: whether `of_path` is
    /// `base_path` or inside it, both canonicalized.
    ///
    /// # Errors
    ///
    /// A `RuntimeException` for a `~` path without a home directory.
    pub fn is_base_path_in(base_path: &[u8], of_path: &[u8], env: &Env) -> Result<bool, Error> {
        if base_path.is_empty() {
            symfony_deprecation_contracts::trigger_deprecation(
                b"symfony/filesystem",
                b"8.2",
                b"Passing an empty string as the base path to \"Symfony\\Component\\Filesystem\\Path::isBasePath()\" is deprecated, pass \"/\" instead.",
            );
        }

        let base_path = Self::canonicalize_in(base_path, env)?;
        let mut of_path = Self::canonicalize_in(of_path, env)?;
        of_path.push(b'/');
        let end = base_path
            .iter()
            .rposition(|&c| c != b'/')
            .map_or(0, |i| i + 1);
        let mut prefix = base_path[..end].to_vec();
        prefix.push(b'/');
        Ok(of_path.starts_with(&prefix))
    }
}

/// `toLower($string)`: `mb_strtolower()` for valid UTF-8 (the encoding
/// `mb_detect_encoding()` finds for it), else `strtolower()` (ASCII).
fn to_lower(string: &[u8]) -> Vec<u8> {
    match std::str::from_utf8(string) {
        Ok(text) => text.to_lowercase().into_bytes(),
        Err(_) => string.to_ascii_lowercase(),
    }
}

/// The path's scheme with its `://` (`{^[a-zA-Z0-9+.-]{2,}://}`, else
/// `""`) and what follows it.
fn split_scheme(path: &[u8]) -> (&[u8], &[u8]) {
    let name = path
        .iter()
        .take_while(|c| c.is_ascii_alphanumeric() || b"+.-".contains(c))
        .count();
    if name >= 2 && path[name..].starts_with(b"://") {
        path.split_at(name + 3)
    } else {
        (&[], path)
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// Whether the path is a drive (`C:`) or starts with its root (`C:/`,
/// `C:\`), which only Windows has.
fn starts_with_drive_root(path: &[u8]) -> bool {
    cfg!(windows)
        && path.first().is_some_and(u8::is_ascii_alphabetic)
        && path.get(1) == Some(&b':')
        && path.get(2).is_none_or(|&c| is_separator(c))
}

/// `split($path)`: the root (scheme and `/`, or `C:/` on Windows) and the
/// rest.
fn split(path: &[u8]) -> (Vec<u8>, Vec<u8>) {
    if path.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let (scheme, rest) = split_scheme(path);
    let mut root = scheme.to_vec();
    if rest.first() == Some(&b'/') {
        root.push(b'/');
        return (root, rest[1..].to_vec());
    }
    // "C:" or "C:/"; upstream does not take "C:\", the path is normalized
    if starts_with_drive_root(rest) && rest.get(2) != Some(&b'\\') {
        root.extend_from_slice(&rest[..2]);
        root.push(b'/');
        return (root, rest.get(3..).unwrap_or_default().to_vec());
    }
    (root, rest.to_vec())
}

/// `findCanonicalParts($root, $pathWithoutRoot)`.
fn find_canonical_parts(root: &[u8], path: &[u8]) -> Vec<Vec<u8>> {
    let mut parts: Vec<Vec<u8>> = Vec::new();
    for part in path.split(|&c| c == b'/') {
        if part == b"." || part.is_empty() {
            continue;
        }
        if part == b".." && parts.last().is_some_and(|last| last != b"..") {
            parts.pop();
            continue;
        }
        if part != b".." || root.is_empty() {
            parts.push(part.to_vec());
        }
    }
    parts
}
