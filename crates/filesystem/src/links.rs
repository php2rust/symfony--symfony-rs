//! Port of the link and mirror methods of
//! Symfony\Component\Filesystem\Filesystem.php: `exists()`, `symlink()`,
//! `hardlink()`, `makePathRelative()` and `mirror()`.
//!
//! `mirror()` takes the paths to copy as an iterator of path names (the
//! `getPathname()` of PHP's `\SplFileInfo` items); without one it walks
//! the origin as PHP's `RecursiveIteratorIterator` over a
//! `RecursiveDirectoryIterator` (`SKIP_DOTS`, `SELF_FIRST`): entries in
//! the order the system lists them, and a directory is listed when the
//! walk goes into it, after the loop body for the directory itself ran
//! (files created there by then are listed too, as in PHP). A directory
//! the walk cannot open is PHP's `UnexpectedValueException` message, as
//! a [`Class::Runtime`] error. Paths are local; on Windows separators are
//! not changed.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/filesystem Filesystem.php

use std::collections::HashSet;

use symfony_finder::fs;

use crate::filesystem::{Filesystem, PHP_MAXPATHLEN};
use crate::path::Path;
use crate::php::{self, Boxed};
use crate::{Class, Error};

/// The options of [`Filesystem::mirror`] (PHP's `$options` array).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "PHP's array of boolean options"
)]
pub struct MirrorOptions {
    /// `override`: target files newer than origin files are overwritten.
    pub r#override: bool,
    /// `follow_symlinks`: copy what links point to instead of the links.
    pub follow_symlinks: Option<bool>,
    /// `copy_on_windows` (deprecated since 8.1): `follow_symlinks`.
    pub copy_on_windows: Option<bool>,
    /// `delete`: remove target files that are not in the origin.
    pub delete: bool,
}

fn quoted(prefix: &str, path: &[u8], suffix: &str) -> Vec<u8> {
    let mut message = prefix.as_bytes().to_vec();
    message.extend_from_slice(path);
    message.extend_from_slice(suffix.as_bytes());
    message
}

/// `rtrim($path, '/\\')`.
fn rtrim_separators(path: &[u8]) -> &[u8] {
    let end = path
        .iter()
        .rposition(|&b| b != b'/' && b != b'\\')
        .map_or(0, |i| i + 1);
    &path[..end]
}

/// `$dir.DIRECTORY_SEPARATOR.$name`.
fn join(dir: &[u8], name: &[u8]) -> Vec<u8> {
    let mut path = dir.to_vec();
    path.push(std::path::MAIN_SEPARATOR as u8);
    path.extend_from_slice(name);
    path
}

/// `RecursiveIteratorIterator(new RecursiveDirectoryIterator($dir,
/// SKIP_DOTS [| FOLLOW_SYMLINKS]), SELF_FIRST)`: path names, a directory
/// before its entries, each directory listed when the walk goes into it.
#[derive(Debug)]
pub struct RecursiveDirectoryIterator {
    /// The entries left in each open directory, the innermost last.
    stack: Vec<std::vec::IntoIter<Vec<u8>>>,
    /// The last path given: its entries come next if it has children.
    last: Option<Vec<u8>>,
    follow_symlinks: bool,
    /// The real path that is left out, with what is in it.
    excluded: Option<Vec<u8>>,
}

impl RecursiveDirectoryIterator {
    /// The walk of `dir`, which is listed now.
    ///
    /// # Errors
    ///
    /// PHP's `UnexpectedValueException` message when `dir` cannot be
    /// opened.
    pub fn new(dir: &[u8], follow_symlinks: bool) -> Result<Self, Error> {
        let entries = Self::entries(dir)?;
        Ok(Self {
            stack: vec![entries.into_iter()],
            last: None,
            follow_symlinks,
            excluded: None,
        })
    }

    /// Leaves out the entry whose real path is `real_path`, with what is
    /// in it (PHP's `RecursiveCallbackFilterIterator` in `mirror()`).
    fn excluding(mut self, real_path: Option<Vec<u8>>) -> Self {
        self.excluded = real_path;
        self
    }

    fn entries(dir: &[u8]) -> Result<Vec<Vec<u8>>, Error> {
        let names = fs::read_dir(dir).map_err(|reason| {
            let mut message = quoted(
                "RecursiveDirectoryIterator::__construct(",
                dir,
                "): Failed to open directory: ",
            );
            message.extend_from_slice(reason.as_bytes());
            Error::new(Class::Runtime, message)
        })?;
        Ok(names.iter().map(|name| join(dir, name)).collect())
    }

    /// `hasChildren()`: a directory, not a link unless links are
    /// followed.
    fn has_children(&self, path: &[u8]) -> bool {
        fs::is_dir(path) && (self.follow_symlinks || !fs::is_link(path))
    }
}

impl Iterator for RecursiveDirectoryIterator {
    type Item = Result<Vec<u8>, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(last) = self.last.take()
            && self.has_children(&last)
        {
            match Self::entries(&last) {
                Ok(entries) => self.stack.push(entries.into_iter()),
                Err(e) => return Some(Err(e)),
            }
        }
        loop {
            let entries = self.stack.last_mut()?;
            if let Some(path) = entries.next() {
                if self.excluded.is_some() && fs::realpath(&path) == self.excluded {
                    continue;
                }
                self.last = Some(path.clone());
                return Some(Ok(path));
            }
            self.stack.pop();
        }
    }
}

/// `RecursiveIteratorIterator(new RecursiveDirectoryIterator($dir,
/// SKIP_DOTS), CHILD_FIRST)`, listed at once: entries before their
/// directory.
fn child_first(dir: &[u8], paths: &mut Vec<Vec<u8>>) -> Result<(), Error> {
    for path in RecursiveDirectoryIterator::entries(dir)? {
        if fs::is_dir(&path) && !fs::is_link(&path) {
            child_first(&path, paths)?;
        }
        paths.push(path);
    }
    Ok(())
}

impl Filesystem {
    /// `exists($files)`: whether every file exists.
    ///
    /// # Errors
    ///
    /// An `IOException` for a path longer than `PHP_MAXPATHLEN - 2`.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn exists(&self, files: &[&[u8]]) -> Result<bool, Error> {
        let max_path_length = PHP_MAXPATHLEN - 2;
        for &file in files {
            if file.len() > max_path_length {
                return Err(Error::io(
                    format!(
                        "Could not check if file exist because path length exceeds {max_path_length} characters."
                    ),
                    Some(file),
                ));
            }
            if !fs::file_exists(file) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `symlink($originDir, $targetDir)`: a link that already points to
    /// `origin_dir` is kept, another one replaced.
    ///
    /// # Errors
    ///
    /// An `IOException` when the parent directory or the link cannot be
    /// made.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn symlink(&self, origin_dir: &[u8], target_dir: &[u8]) -> Result<(), Error> {
        self.mkdir(&fs::dirname(target_dir), 0o777)?;

        if fs::is_link(target_dir) {
            if php::readlink(target_dir).as_deref() == Some(origin_dir) {
                return Ok(());
            }
            self.remove(&[target_dir])?;
        }

        let Boxed { value, warning } = php::symlink(origin_dir, target_dir);
        if !value {
            return Err(link_exception(origin_dir, target_dir, "symbolic", warning));
        }
        Ok(())
    }

    /// `hardlink($originFile, $targetFiles)`: a target that is already a
    /// link to the origin's inode is kept, another file replaced.
    ///
    /// # Errors
    ///
    /// A `FileNotFoundException` when the origin is missing or not a
    /// file, an `IOException` when a link cannot be made.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn hardlink(&self, origin_file: &[u8], target_files: &[&[u8]]) -> Result<(), Error> {
        if !self.exists(&[origin_file])? {
            return Err(Error::file_not_found(
                quoted("File \"", origin_file, "\" could not be found."),
                origin_file,
            ));
        }

        if !fs::is_file(origin_file) {
            return Err(Error::new(
                Class::FileNotFound,
                quoted("Origin file \"", origin_file, "\" is not a file."),
            ));
        }

        for &target_file in target_files {
            if fs::is_file(target_file) {
                if php::fileinode(origin_file) == php::fileinode(target_file) {
                    continue;
                }
                self.remove(&[target_file])?;
            }

            let Boxed { value, warning } = php::link(origin_file, target_file);
            if !value {
                return Err(link_exception(origin_file, target_file, "hard", warning));
            }
        }
        Ok(())
    }

    /// `makePathRelative($endPath, $startPath)`: the path from
    /// `start_path` to `end_path`, both absolute, with a trailing `/`
    /// unless `end_path` is an existing file.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a relative path.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn make_path_relative(&self, end_path: &[u8], start_path: &[u8]) -> Result<Vec<u8>, Error> {
        if !self.is_absolute_path(start_path) {
            return Err(Error::new(
                Class::InvalidArgument,
                quoted("The start path \"", start_path, "\" is not absolute."),
            ));
        }
        if !self.is_absolute_path(end_path) {
            return Err(Error::new(
                Class::InvalidArgument,
                quoted("The end path \"", end_path, "\" is not absolute."),
            ));
        }

        let original_end_path = end_path;
        let (end_path, start_path) = if cfg!(windows) {
            (separators(end_path), separators(start_path))
        } else {
            (end_path.to_vec(), start_path.to_vec())
        };

        let (end_path, end_drive_letter) = split_drive_letter(&end_path);
        let (start_path, start_drive_letter) = split_drive_letter(&start_path);

        let start_path_arr = split_path(start_path);
        let end_path_arr = split_path(end_path);

        if let (Some(end_drive), Some(start_drive)) = (end_drive_letter, start_drive_letter)
            && end_drive != start_drive
        {
            // End path is on another drive, so no relative path exists
            let mut path = vec![end_drive, b':', b'/'];
            if !end_path_arr.is_empty() {
                path.extend_from_slice(&end_path_arr.join(&b'/'));
                path.push(b'/');
            }
            return Ok(path);
        }

        // Find for which directory the common path stops
        let index = start_path_arr
            .iter()
            .zip(&end_path_arr)
            .take_while(|(start, end)| start == end)
            .count();

        // Determine how deep the start path is relative to the common
        // path (ie, "web/bundles" = 2 levels)
        let depth = start_path_arr.len() - index;

        // Repeated "../" for each level need to reach the common path
        let mut relative_path = b"../".repeat(depth);

        let end_path_remainder = end_path_arr[index..].join(&b'/');

        // Construct $endPath from traversing to the common path, then to
        // the remaining $endPath
        if !end_path_remainder.is_empty() {
            relative_path.extend_from_slice(&end_path_remainder);
            relative_path.push(b'/');
        }

        // Remove ending "/" if $endPath points to an existing file
        if relative_path.ends_with(b"/") && fs::is_file(original_end_path) {
            relative_path.pop();
        }

        Ok(if relative_path.is_empty() {
            b"./".to_vec()
        } else {
            relative_path
        })
    }

    /// `mirror($originDir, $targetDir, $iterator, $options)`: copies the
    /// files and directories `iterator` gives (path names under
    /// `origin_dir`), else all of the origin, into `target_dir`; links
    /// are copied as links unless `follow_symlinks`.
    ///
    /// # Errors
    ///
    /// An `IOException` when the origin is missing, a path has an
    /// unknown type, or a copy, link or directory cannot be made.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn mirror(
        &self,
        origin_dir: &[u8],
        target_dir: &[u8],
        iterator: Option<&mut dyn Iterator<Item = Result<Vec<u8>, Error>>>,
        options: MirrorOptions,
    ) -> Result<(), Error> {
        if options.copy_on_windows.is_some() {
            symfony_deprecation_contracts::trigger_deprecation(
                b"symfony/filesystem",
                b"8.1",
                b"Calling \"Symfony\\Component\\Filesystem\\Filesystem::mirror()\" with option \"copy_on_windows\" is deprecated, use option \"follow_symlinks\" instead.",
            );
        }

        let target_dir = rtrim_separators(target_dir);
        let origin_dir = rtrim_separators(origin_dir);
        let origin_dir_len = origin_dir.len();

        if !fs::is_dir(origin_dir) {
            return Err(Error::io(
                quoted(
                    "The origin directory specified \"",
                    origin_dir,
                    "\" was not found.",
                ),
                Some(origin_dir),
            ));
        }

        // Iterate in destination folder to remove obsolete entries
        if options.delete && self.exists(&[target_dir])? {
            let real_path =
                |dir: &[u8]| fs::realpath(dir).map_or_else(|| Path::canonicalize(dir), Ok);
            let origin_path = real_path(origin_dir)?;
            let target_path = real_path(target_dir)?;
            if origin_path != target_path && Path::is_base_path(&target_path, &origin_path)? {
                let mut message = quoted(
                    "Cannot delete obsolete files in \"",
                    target_dir,
                    "\" because it contains the source directory \"",
                );
                message.extend_from_slice(origin_dir);
                message.extend_from_slice(b"\".");
                return Err(Error::io(message, Some(target_dir)));
            }

            let mut obsolete = Vec::new();
            child_first(target_dir, &mut obsolete)?;
            let target_dir_len = target_dir.len();
            for file in obsolete {
                let mut origin = origin_dir.to_vec();
                origin.extend_from_slice(&file[target_dir_len..]);
                if !self.exists(&[&origin])? {
                    self.remove(&[&file])?;
                }
            }
        }

        let follow_symlinks = options
            .follow_symlinks
            .or(options.copy_on_windows)
            .unwrap_or(false);

        self.mkdir(target_dir, 0o777)?;
        let mut walk;
        let iterator: &mut dyn Iterator<Item = Result<Vec<u8>, Error>> =
            if let Some(iterator) = iterator {
                iterator
            } else {
                let target_path = fs::realpath(target_dir);
                let target_inside_origin = match (&target_path, fs::realpath(origin_dir)) {
                    (Some(target), Some(origin)) => Path::is_base_path(&origin, target)?,
                    _ => false,
                };
                walk = RecursiveDirectoryIterator::new(origin_dir, follow_symlinks)?
                    .excluding(target_path.filter(|_| target_inside_origin));
                &mut walk
            };

        let mut files_created_while_mirroring: HashSet<Vec<u8>> = HashSet::new();

        for file in iterator {
            let file = file?;
            let real_path = fs::realpath(&file);
            if file == target_dir
                || real_path.as_deref() == Some(target_dir)
                || real_path
                    .as_ref()
                    .is_some_and(|p| files_created_while_mirroring.contains(p))
            {
                continue;
            }

            let mut target = target_dir.to_vec();
            target.extend_from_slice(file.get(origin_dir_len..).unwrap_or_default());
            files_created_while_mirroring.insert(target.clone());

            if !follow_symlinks && fs::is_link(&file) {
                let link_target = php::readlink(&file).unwrap_or_default();
                self.symlink(&link_target, &target)?;
            } else if fs::is_dir(&file) {
                self.mkdir(&target, 0o777)?;
            } else if fs::is_file(&file) {
                self.copy(&file, &target, options.r#override)?;
            } else {
                return Err(Error::io(
                    quoted("Unable to guess \"", &file, "\" file type."),
                    Some(&file),
                ));
            }
        }
        Ok(())
    }
}

/// `linkException()`.
fn link_exception(origin: &[u8], target: &[u8], link_type: &str, warning: Option<String>) -> Error {
    let mut message = format!("Failed to create \"{link_type}\" link from \"").into_bytes();
    message.extend_from_slice(origin);
    message.extend_from_slice(b"\" to \"");
    message.extend_from_slice(target);
    message.extend_from_slice(b"\": ");
    message.extend_from_slice(warning.unwrap_or_default().as_bytes());
    Error::io(message, Some(target))
}

/// `str_replace('\\', '/', $path)`.
fn separators(path: &[u8]) -> Vec<u8> {
    path.iter()
        .map(|&b| if b == b'\\' { b'/' } else { b })
        .collect()
}

/// A path without its drive letter (`C:/x` gives `/x` and `C`).
fn split_drive_letter(path: &[u8]) -> (&[u8], Option<u8>) {
    if path.len() > 2 && path[1] == b':' && path[2] == b'/' && path[0].is_ascii_alphabetic() {
        (&path[2..], Some(path[0].to_ascii_uppercase()))
    } else {
        (path, None)
    }
}

/// The segments of a path, `.` and `..` resolved.
fn split_path(path: &[u8]) -> Vec<&[u8]> {
    let mut result: Vec<&[u8]> = Vec::new();
    for segment in trim_slash(path).split(|&b| b == b'/') {
        match segment {
            b".." => {
                result.pop();
            }
            b"." | b"" => {}
            segment => result.push(segment),
        }
    }
    result
}

/// `trim($path, '/')`.
fn trim_slash(path: &[u8]) -> &[u8] {
    let start = path.iter().position(|&b| b != b'/').unwrap_or(path.len());
    let end = path
        .iter()
        .rposition(|&b| b != b'/')
        .map_or(start, |i| i + 1);
    &path[start..end]
}
