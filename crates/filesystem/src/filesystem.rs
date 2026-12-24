//! Port of Symfony\Component\Filesystem\Filesystem.php: `dumpFile()`
//! with what it calls (`mkdir()`, `tempnam()`, `rename()`, `readlink()`),
//! `readFile()`, `chmod()`, `copy()`, `remove()`, `isAbsolutePath()`,
//! `touch()`, `chown()`, `chgrp()`, `appendToFile()` and `tempnam()` with
//! a suffix, on local paths and `file://` URLs.
//!
//! `dumpFile()` is upstream's atomic write: a temporary file in the
//! target's directory (`tempnam()`, mode 0600), the content, the target's
//! mode (or `0666 & ~umask()`), then `rename()` over the target; the
//! temporary file is removed when a step fails. A symbolic link is
//! followed and its target written. Content is a string (`&[u8]`) or,
//! for a stream resource, any [`std::io::Read`].
//!
//! Other stream wrappers (`compress.zlib://`, user wrappers) are refused
//! with [`Class::Unsupported`], except where `tempnam()` meets them (see
//! [`php::fopen_exclusive`]). `PHP_MAXPATHLEN` is 4096 (Linux).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/filesystem Filesystem.php

use php2rs_compatibility_tools::value as php_value;
use symfony_finder::fs;

use crate::path::Path;
use crate::php::{self, Boxed};
use crate::{Class, Error};

/// `PHP_MAXPATHLEN` on Linux.
pub const PHP_MAXPATHLEN: usize = 4096;

/// `new Filesystem()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Filesystem;

fn quoted(prefix: &str, path: &[u8], suffix: &str) -> Vec<u8> {
    let mut message = prefix.as_bytes().to_vec();
    message.extend_from_slice(path);
    message.extend_from_slice(suffix.as_bytes());
    message
}

fn with_warning(mut message: Vec<u8>, warning: Option<String>) -> Vec<u8> {
    message.extend_from_slice(warning.unwrap_or_default().as_bytes());
    message
}

/// `getSchemeAndHierarchy($filename)`.
fn scheme_and_hierarchy(filename: &[u8]) -> (Option<&[u8]>, &[u8]) {
    match filename.array_windows().position(|w| w == b"://") {
        Some(at) => (Some(&filename[..at]), &filename[at + 3..]),
        None => (None, filename),
    }
}

/// Refuses a path on a stream wrapper this port has no counterpart for.
fn local_only(path: &[u8]) -> Result<(), Error> {
    match fs::scheme(path) {
        Some(s) if !s.eq_ignore_ascii_case(b"file") => Err(Error::new(
            Class::Unsupported,
            quoted(
                "Stream wrappers other than file:// are not ported: \"",
                path,
                "\".",
            ),
        )),
        _ => Ok(()),
    }
}

impl Filesystem {
    pub fn new() -> Self {
        Self
    }

    /// `mkdir($dirs, $mode)` for one directory, recursively.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn mkdir(&self, dir: &[u8], mode: u32) -> Result<(), Error> {
        local_only(dir)?;
        if fs::is_dir(dir) {
            return Ok(());
        }
        let Boxed { value, warning } = php::mkdir_recursive(dir, mode);
        if !value && !fs::is_dir(dir) {
            return Err(Error::io(
                with_warning(quoted("Failed to create \"", dir, "\": "), warning),
                Some(dir),
            ));
        }
        Ok(())
    }

    /// `chmod($files, $mode, $umask)` (not recursive): `mode & ~umask`.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn chmod(&self, files: &[&[u8]], mode: u32, umask: u32) -> Result<(), Error> {
        for &file in files {
            local_only(file)?;
            let Boxed { value, warning } = php::chmod(file, mode & !umask);
            if !value {
                return Err(Error::io(
                    with_warning(quoted("Failed to chmod file \"", file, "\": "), warning),
                    Some(file),
                ));
            }
        }
        Ok(())
    }

    /// `rename($origin, $target, $overwrite)`; a directory that cannot
    /// be renamed (another device) is mirrored, then removed.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn rename(&self, origin: &[u8], target: &[u8], overwrite: bool) -> Result<(), Error> {
        local_only(origin)?;
        local_only(target)?;
        if !overwrite && Self::is_readable(target)? {
            return Err(Error::io(
                quoted(
                    "Cannot rename because the target \"",
                    target,
                    "\" already exists.",
                ),
                Some(target),
            ));
        }
        let Boxed { value, warning } = php::rename(origin, target);
        if !value {
            if fs::is_dir(origin) {
                // https://bugs.php.net/54097, https://php.net/rename#113943
                self.mirror(
                    origin,
                    target,
                    None,
                    crate::MirrorOptions {
                        r#override: overwrite,
                        delete: overwrite,
                        ..crate::MirrorOptions::default()
                    },
                )?;
                return self.remove(&[origin]);
            }
            let mut message = quoted("Cannot rename \"", origin, "\" to \"");
            message.extend_from_slice(target);
            message.extend_from_slice(b"\": ");
            return Err(Error::io(with_warning(message, warning), Some(target)));
        }
        Ok(())
    }

    /// `isReadable($filename)`.
    fn is_readable(filename: &[u8]) -> Result<bool, Error> {
        let max = PHP_MAXPATHLEN - 2;
        if filename.len() > max {
            return Err(Error::io(
                format!(
                    "Could not check if file is readable because path length exceeds {max} characters."
                ),
                Some(filename),
            ));
        }
        Ok(fs::is_readable(filename))
    }

    /// `readlink($path, false)`: the target as stored, or `None` when
    /// `path` is not a link.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn readlink(&self, path: &[u8]) -> Option<Vec<u8>> {
        if !fs::is_link(path) {
            return None;
        }
        php::readlink(path)
    }

    /// `tempnam($dir, $prefix)`: [`Filesystem::tempnam_with_suffix`]
    /// with no suffix.
    ///
    /// # Errors
    ///
    /// An `IOException` when no file can be created.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn tempnam(&self, dir: &[u8], prefix: &[u8]) -> Result<Vec<u8>, Error> {
        self.tempnam_with_suffix(dir, prefix, b"")
    }

    /// `tempnam($dir, $prefix, $suffix)`: without a suffix, in a local,
    /// `file://` or `gs://` directory, PHP's `tempnam()` (the prefix cut
    /// to 63 bytes; `file://` kept on the result); otherwise up to ten
    /// tries of `<dir>/<prefix><8 hex digits><suffix>` opened with
    /// `fopen($name, 'x+')` (see [`php::fopen_exclusive`] for the
    /// wrappers).
    ///
    /// # Errors
    ///
    /// An `IOException` when no file can be created, and
    /// [`Class::Unsupported`] for the `phar://`, `glob://`, `data:`,
    /// `compress.bzip2://` and `zip://` wrappers.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn tempnam_with_suffix(
        &self,
        dir: &[u8],
        prefix: &[u8],
        suffix: &[u8],
    ) -> Result<Vec<u8>, Error> {
        let (scheme, hierarchy) = scheme_and_hierarchy(dir);
        if matches!(scheme, None | Some(b"file" | b"gs")) && suffix.is_empty() {
            // rtrim(substr($prefix, 0, 63))
            let prefix = &prefix[..prefix.len().min(63)];
            let end = prefix
                .iter()
                .rposition(|c| !matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b))
                .map_or(0, |i| i + 1);
            let Boxed { value, warning } = php::tempnam(hierarchy, &prefix[..end]);
            return match value {
                Some(file) => match scheme {
                    Some(s) if s != b"gs" => {
                        let mut out = s.to_vec();
                        out.extend_from_slice(b"://");
                        out.extend_from_slice(&file);
                        Ok(out)
                    }
                    _ => Ok(file),
                },
                None => Err(Error::io(
                    with_warning(b"A temporary file could not be created: ".to_vec(), warning),
                    None,
                )),
            };
        }

        let mut last_error = None;
        for _ in 0..10 {
            let mut tmp_file = dir.to_vec();
            tmp_file.push(b'/');
            tmp_file.extend_from_slice(prefix);
            tmp_file.extend_from_slice(&random_hex());
            tmp_file.extend_from_slice(suffix);
            match php::fopen_exclusive(&tmp_file) {
                Ok(()) => return Ok(tmp_file),
                Err(Some(warning)) => last_error = Some(warning),
                Err(None) => {
                    return Err(Error::new(
                        Class::Unsupported,
                        quoted("This stream wrapper is not ported: \"", dir, "\"."),
                    ));
                }
            }
        }
        Err(Error::io(
            with_warning(
                b"A temporary file could not be created: ".to_vec(),
                last_error,
            ),
            None,
        ))
    }

    /// `dumpFile($filename, $content)`: writes atomically.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn dump_file(&self, filename: &[u8], content: &[u8]) -> Result<(), Error> {
        local_only(filename)?;
        let dir = fs::dirname(filename);
        if fs::is_link(filename)
            && let Some(link) = self
                .readlink(filename)
                .filter(|t| !t.is_empty() && t != b"0")
        {
            let target = Path::make_absolute(&link, &dir)?;
            return self.dump_file(&target, content);
        }
        if !fs::is_dir(&dir) {
            self.mkdir(&dir, 0o777)?;
        }
        let base = basename(filename);
        let tmp = self.tempnam(&dir, &base)?;
        let result = (|| {
            let Boxed { value, warning } = php::file_put_contents(&tmp, content);
            if value.is_none() {
                return Err(Error::io(
                    with_warning(quoted("Failed to write file \"", filename, "\": "), warning),
                    Some(filename),
                ));
            }
            let mode = php::fileperms(filename)
                .filter(|&m| m != 0)
                .unwrap_or_else(|| 0o666 & !php::umask());
            php::chmod(&tmp, mode);
            self.rename(&tmp, filename, true)
        })();
        if fs::file_exists(&tmp) {
            if cfg!(windows) && !php::is_writable(&tmp) {
                php::chmod(&tmp, php::fileperms(&tmp).unwrap_or(0) | 0o200);
            }
            php::unlink(&tmp);
        }
        result
    }

    /// `readFile($filename)`.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn read_file(&self, filename: &[u8]) -> Result<Vec<u8>, Error> {
        local_only(filename)?;
        if fs::is_dir(filename) {
            return Err(Error::io(
                quoted(
                    "Failed to read file \"",
                    filename,
                    "\": File is a directory.",
                ),
                None,
            ));
        }
        php::file_get_contents(filename).map_err(|warning| {
            Error::io(
                with_warning(
                    quoted("Failed to read file \"", filename, "\": "),
                    Some(warning),
                ),
                Some(filename),
            )
        })
    }
}

impl Filesystem {
    /// `isAbsolutePath($file)`: `Path::isAbsolute()`.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn is_absolute_path(&self, file: &[u8]) -> bool {
        Path::is_absolute(file)
    }

    /// `copy($originFile, $targetFile, $overwriteNewerFiles)`: copies a
    /// local file unless the target exists and is as new (whole seconds),
    /// keeping the source's mode (masked by the umask) and modification
    /// time.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn copy(
        &self,
        origin_file: &[u8],
        target_file: &[u8],
        overwrite_newer_files: bool,
    ) -> Result<(), Error> {
        local_only(origin_file)?;
        local_only(target_file)?;
        if !fs::is_file(origin_file) {
            return Err(Error::file_not_found(
                quoted(
                    "Failed to copy \"",
                    origin_file,
                    "\" because file does not exist.",
                ),
                origin_file,
            ));
        }
        self.mkdir(&fs::dirname(target_file), 0o777)?;

        let do_copy = if !overwrite_newer_files && fs::is_file(target_file) {
            php::filemtime(origin_file) > php::filemtime(target_file)
        } else {
            true
        };
        if !do_copy {
            return Ok(());
        }

        let failed_to_copy = |suffix: &str| {
            let mut message = quoted("Failed to copy \"", origin_file, "\" to \"");
            message.extend_from_slice(target_file);
            message.extend_from_slice(suffix.as_bytes());
            message
        };
        let mut source = php::fopen_read(origin_file).map_err(|warning| {
            Error::io(
                with_warning(
                    failed_to_copy("\" because source file could not be opened for reading: "),
                    Some(warning),
                ),
                Some(origin_file),
            )
        })?;
        let mut target = php::fopen_write(target_file).map_err(|warning| {
            Error::io(
                with_warning(
                    failed_to_copy("\" because target file could not be opened for writing: "),
                    Some(warning),
                ),
                Some(origin_file),
            )
        })?;
        // stream_copy_to_stream(): what was read and written before a
        // failure
        let bytes_copied = std::io::copy(&mut source, &mut target).unwrap_or(0);
        drop((source, target));

        if !fs::is_file(target_file) {
            return Err(Error::io(failed_to_copy("\"."), Some(origin_file)));
        }
        let mode = php::fileperms(origin_file).unwrap_or(0) & 0o777 & !php::umask();
        php::chmod(target_file, mode);
        if let Some(mtime) = php::filemtime(origin_file) {
            php::touch(target_file, mtime);
        }
        let bytes_origin = php::filesize(origin_file).unwrap_or(0);
        if bytes_copied != bytes_origin {
            let mut message = quoted(
                "Failed to copy the whole content of \"",
                origin_file,
                "\" to \"",
            );
            message.extend_from_slice(target_file);
            message.extend_from_slice(
                format!("\" ({bytes_copied} of {bytes_origin} bytes copied).").as_bytes(),
            );
            return Err(Error::io(message, Some(origin_file)));
        }
        Ok(())
    }

    /// `remove($files)`: files, links and directories (recursively);
    /// missing paths are ignored. A directory is first renamed to a
    /// hidden name beside it, so a failure halfway leaves the original
    /// name free, and renamed back when it cannot be removed.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn remove(&self, files: &[&[u8]]) -> Result<(), Error> {
        for file in files {
            local_only(file)?;
        }
        let files: Vec<Vec<u8>> = files.iter().map(|f| f.to_vec()).collect();
        do_remove(files, false)
    }
}

/// `toIterable($files)` of upstream: a path, a list or any iterator of
/// paths in Rust.
impl Filesystem {
    /// `mkdir($dirs, $mode)` for a list (PHP's array) or an iterator
    /// (its `Traversable`) of directories, each made recursively.
    ///
    /// # Errors
    ///
    /// An `IOException` for the first directory that cannot be made.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn mkdir_all<I>(&self, dirs: I, mode: u32) -> Result<(), Error>
    where
        I: IntoIterator,
        I::Item: AsRef<[u8]>,
    {
        dirs.into_iter()
            .try_for_each(|dir| self.mkdir(dir.as_ref(), mode))
    }

    /// `touch($files, $time, $atime)`: creates missing files and sets
    /// the modification time to `time` (now when `None`) and the access
    /// time to `atime` (else `time`).
    ///
    /// # Errors
    ///
    /// An `IOException` for the first file that cannot be touched.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn touch<I>(&self, files: I, time: Option<i64>, atime: Option<i64>) -> Result<(), Error>
    where
        I: IntoIterator,
        I::Item: AsRef<[u8]>,
    {
        for file in files {
            let file = file.as_ref();
            local_only(file)?;
            let times = time.map(|time| (time, atime.unwrap_or(time)));
            let Boxed { value, warning } = php::touch_times(file, times);
            if !value {
                return Err(Error::io(
                    with_warning(quoted("Failed to touch \"", file, "\": "), warning),
                    Some(file),
                ));
            }
        }
        Ok(())
    }

    /// `chmod($files, $mode, $umask, true)`: like [`Filesystem::chmod`],
    /// then into each directory that is not a link, recursively.
    ///
    /// # Errors
    ///
    /// An `IOException` for the first file whose mode cannot be set.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn chmod_recursive<I>(&self, files: I, mode: u32, umask: u32) -> Result<(), Error>
    where
        I: IntoIterator,
        I::Item: AsRef<[u8]>,
    {
        for file in files {
            let file = file.as_ref();
            self.chmod(&[file], mode, umask)?;
            if fs::is_dir(file) && !fs::is_link(file) {
                self.chmod_recursive(children(file), mode, umask)?;
            }
        }
        Ok(())
    }

    /// `chown($files, $user, $recursive)`: a link's own owner is set
    /// (`lchown()`); with `recursive`, a directory's entries first.
    ///
    /// # Errors
    ///
    /// An `IOException` for the first file whose owner cannot be set.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn chown<I>(&self, files: I, user: php::Owner<'_>, recursive: bool) -> Result<(), Error>
    where
        I: IntoIterator,
        I::Item: AsRef<[u8]>,
    {
        chown_files(files, user, recursive)
    }

    /// `chgrp($files, $group, $recursive)`: a link's own group is set
    /// (`lchgrp()`); with `recursive`, a directory's entries first.
    ///
    /// # Errors
    ///
    /// An `IOException` for the first file whose group cannot be set.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn chgrp<I>(&self, files: I, group: php::Owner<'_>, recursive: bool) -> Result<(), Error>
    where
        I: IntoIterator,
        I::Item: AsRef<[u8]>,
    {
        chgrp_files(files, group, recursive)
    }

    /// `readlink($path, true)`: the canonical path (`realpath()`) when
    /// `path` exists, links resolved; `None` otherwise.
    ///
    /// # Errors
    ///
    /// An `IOException` for a path longer than `PHP_MAXPATHLEN - 2`.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn readlink_canonicalize(&self, path: &[u8]) -> Result<Option<Vec<u8>>, Error> {
        if !self.exists(&[path])? {
            return Ok(None);
        }
        Ok(fs::realpath(path))
    }

    /// `dumpFile($filename, $resource)`: the rest of a stream (here any
    /// reader) written as [`Filesystem::dump_file`] writes a string.
    ///
    /// # Errors
    ///
    /// An `IOException` when the stream cannot be read or the file
    /// written.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn dump_file_from(
        &self,
        filename: &[u8],
        content: &mut dyn std::io::Read,
    ) -> Result<(), Error> {
        let content = read_stream(filename, content)?;
        self.dump_file(filename, &content)
    }

    /// `appendToFile($filename, $content, $lock)`: appends (under an
    /// exclusive lock if asked), creating missing directories and the
    /// file; links are followed.
    ///
    /// # Errors
    ///
    /// An `IOException` when a directory or the file cannot be written.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn append_to_file(&self, filename: &[u8], content: &[u8], lock: bool) -> Result<(), Error> {
        local_only(filename)?;
        let dir = fs::dirname(filename);
        if !fs::is_dir(&dir) {
            self.mkdir(&dir, 0o777)?;
        }
        let Boxed { value, warning } = php::file_append_contents(filename, content, lock);
        if value.is_none() {
            return Err(Error::io(
                with_warning(quoted("Failed to write file \"", filename, "\": "), warning),
                Some(filename),
            ));
        }
        Ok(())
    }

    /// `appendToFile($filename, $resource, $lock)`: the rest of a stream
    /// (here any reader) appended as [`Filesystem::append_to_file`]
    /// appends a string.
    ///
    /// # Errors
    ///
    /// An `IOException` when the stream cannot be read or the file
    /// written.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn append_to_file_from(
        &self,
        filename: &[u8],
        content: &mut dyn std::io::Read,
        lock: bool,
    ) -> Result<(), Error> {
        let content = read_stream(filename, content)?;
        self.append_to_file(filename, &content, lock)
    }
}

/// `chown()` of each file, recursively.
fn chown_files<I>(files: I, user: php::Owner<'_>, recursive: bool) -> Result<(), Error>
where
    I: IntoIterator,
    I::Item: AsRef<[u8]>,
{
    for file in files {
        let file = file.as_ref();
        local_only(file)?;
        if recursive && fs::is_dir(file) && !fs::is_link(file) {
            chown_files(children(file), user, true)?;
        }
        let Boxed { value, warning } = php::chown(file, user, fs::is_link(file));
        if !value {
            return Err(Error::io(
                with_warning(quoted("Failed to chown file \"", file, "\": "), warning),
                Some(file),
            ));
        }
    }
    Ok(())
}

/// `chgrp()` of each file, recursively.
fn chgrp_files<I>(files: I, group: php::Owner<'_>, recursive: bool) -> Result<(), Error>
where
    I: IntoIterator,
    I::Item: AsRef<[u8]>,
{
    for file in files {
        let file = file.as_ref();
        local_only(file)?;
        if recursive && fs::is_dir(file) && !fs::is_link(file) {
            chgrp_files(children(file), group, true)?;
        }
        let Boxed { value, warning } = php::chgrp(file, group, fs::is_link(file));
        if !value {
            return Err(Error::io(
                with_warning(quoted("Failed to chgrp file \"", file, "\": "), warning),
                Some(file),
            ));
        }
    }
    Ok(())
}

/// What is left in a stream, as `file_put_contents()` copies a resource.
fn read_stream(filename: &[u8], content: &mut dyn std::io::Read) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    content.read_to_end(&mut bytes).map_err(|e| {
        Error::io(
            with_warning(
                quoted("Failed to write file \"", filename, "\": "),
                Some(php::reason(&e)),
            ),
            Some(filename),
        )
    })?;
    Ok(bytes)
}

/// `new \FilesystemIterator($dir)`: the entries' path names.
fn children(dir: &[u8]) -> Vec<Vec<u8>> {
    fs::read_dir(dir)
        .unwrap_or_default()
        .into_iter()
        .map(|name| {
            let mut child = dir.to_vec();
            child.push(b'/');
            child.extend_from_slice(&name);
            child
        })
        .collect()
}

/// `doRemove($files, $isRecursive)`: in reverse order.
fn do_remove(files: Vec<Vec<u8>>, is_recursive: bool) -> Result<(), Error> {
    for mut file in files.into_iter().rev() {
        if fs::is_link(&file) {
            // https://bugs.php.net/52176: on Windows a link to a
            // directory is removed with rmdir()
            let Boxed { value, warning } = php::unlink_boxed(&file);
            let removed = value || (cfg!(windows) && php::rmdir(&file).value);
            if !removed && fs::file_exists(&file) {
                return Err(Error::io(
                    with_warning(
                        quoted("Failed to remove symlink \"", &file, "\": "),
                        warning,
                    ),
                    None,
                ));
            }
        } else if fs::is_dir(&file) {
            let mut orig_file = None;
            if !is_recursive {
                let mut tmp_name =
                    fs::dirname(&fs::realpath(&file).unwrap_or_else(|| file.clone()));
                tmp_name.extend_from_slice(b"/.!");
                tmp_name.extend_from_slice(&hidden_suffix());
                if fs::file_exists(&tmp_name) {
                    let _ = do_remove(vec![tmp_name.clone()], true);
                }
                if !fs::file_exists(&tmp_name) && php::rename(&file, &tmp_name).value {
                    orig_file = Some(std::mem::replace(&mut file, tmp_name));
                }
            }
            let children: Vec<Vec<u8>> = fs::read_dir(&file)
                .unwrap_or_default()
                .into_iter()
                .map(|name| {
                    let mut child = file.clone();
                    child.push(b'/');
                    child.extend_from_slice(&name);
                    child
                })
                .collect();
            do_remove(children, true)?;
            let Boxed { value, warning } = php::rmdir(&file);
            if !value && fs::file_exists(&file) && !is_recursive {
                if let Some(orig) = orig_file
                    && php::rename(&file, &orig).value
                {
                    file = orig;
                }
                return Err(Error::io(
                    with_warning(
                        quoted("Failed to remove directory \"", &file, "\": "),
                        warning,
                    ),
                    None,
                ));
            }
        } else {
            let Boxed { value, warning } = php::unlink_boxed(&file);
            if !value
                && (warning
                    .as_deref()
                    .is_some_and(|w| w.contains("Permission denied"))
                    || fs::file_exists(&file))
            {
                return Err(Error::io(
                    with_warning(quoted("Failed to remove file \"", &file, "\": "), warning),
                    None,
                ));
            }
        }
    }
    Ok(())
}

/// `bin2hex(random_bytes(4))`.
fn random_hex() -> Vec<u8> {
    let mut bytes = [0u8; 4];
    if getrandom::fill(&mut bytes).is_err() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        bytes = nanos.to_le_bytes();
    }
    bytes
        .iter()
        .flat_map(|b| {
            let digits = b"0123456789abcdef";
            [digits[usize::from(b >> 4)], digits[usize::from(b & 15)]]
        })
        .collect()
}

/// `strrev(strtr(base64_encode(random_bytes(2)), '/=', '-!'))`.
fn hidden_suffix() -> Vec<u8> {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bytes = [0u8; 2];
    if getrandom::fill(&mut bytes).is_err() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        let [a, b, ..] = nanos.to_le_bytes();
        bytes = [a, b];
    }
    // two bytes encode as three characters and one "="
    let n = u32::from(bytes[0]) << 16 | u32::from(bytes[1]) << 8;
    let mut encoded: Vec<u8> = [18, 12, 6]
        .iter()
        .map(|shift| ALPHABET[usize::try_from((n >> shift) & 63).unwrap_or(0)])
        .chain(std::iter::once(b'='))
        .map(|c| match c {
            b'/' => b'-',
            b'=' => b'!',
            c => c,
        })
        .collect();
    encoded.reverse();
    encoded
}

/// PHP's `basename($path)` (no suffix), with `/` as the separator.
pub fn basename(path: &[u8]) -> Vec<u8> {
    php_value::path::basename(path).to_vec()
}
