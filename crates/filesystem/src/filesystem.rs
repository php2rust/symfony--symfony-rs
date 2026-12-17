//! Port of Symfony\Component\Filesystem\Filesystem.php: `dumpFile()`
//! with what it calls (`mkdir()`, `tempnam()`, `rename()`, `readlink()`),
//! `readFile()`, `appendToFile()`, `chmod()`, `chown()`, `chgrp()`,
//! `touch()`, `copy()`, `remove()` and `isAbsolutePath()`, on local paths
//! and `file://` URLs (the link and mirror methods are in
//! [`crate::links`]).
//!
//! `dumpFile()` is upstream's atomic write: a temporary file in the
//! target's directory (`tempnam()`, mode 0600), the content, the target's
//! mode (or `0666 & ~umask()`), then `rename()` over the target; the
//! temporary file is removed when a step fails. A symbolic link is
//! followed and its target written. Content is a string (`&[u8]`); a
//! stream resource has no counterpart here.
//!
//! Other stream wrappers (`gs://`, `compress.zlib://`, user wrappers) and
//! renaming a directory (upstream's `mirror()` fallback) are refused with
//! [`Class::Unsupported`]. `PHP_MAXPATHLEN` is 4096 (Linux).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/filesystem Filesystem.php

use symfony_finder::fs;

use crate::path::Path;
use crate::php::{self, Boxed, Owner, Ownership};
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

    /// `rename($origin, $target, $overwrite)`.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        clippy::unused_self,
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
                return Err(Error::new(
                    Class::Unsupported,
                    quoted(
                        "Renaming a directory by mirroring it is not ported: \"",
                        origin,
                        "\".",
                    ),
                ));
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

    /// `tempnam($dir, $prefix)`: `tempnam_with_suffix()` with no suffix.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn tempnam(&self, dir: &[u8], prefix: &[u8]) -> Result<Vec<u8>, Error> {
        self.tempnam_with_suffix(dir, prefix, b"")
    }

    /// `tempnam($dir, $prefix, $suffix)`. Without a suffix, on a local
    /// directory or a `file://` one (whose scheme is kept on the result),
    /// PHP's `tempnam()`. Otherwise up to 10 names
    /// `<dir>/<prefix><8 hex digits><suffix>`, each opened with `fopen(...,
    /// 'x+')` as a private file; `http://` and `https://` refuse it as
    /// PHP's wrappers do. Other stream wrappers are refused with
    /// [`Class::Unsupported`].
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
        let unsupported = || {
            Error::new(
                Class::Unsupported,
                quoted(
                    "Stream wrappers other than file:// are not ported: \"",
                    dir,
                    "\".",
                ),
            )
        };
        if matches!(scheme, None | Some(b"file")) && suffix.is_empty() {
            // rtrim(substr($prefix, 0, 63))
            let prefix = &prefix[..prefix.len().min(63)];
            let end = prefix
                .iter()
                .rposition(|c| !matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b))
                .map_or(0, |i| i + 1);
            let Boxed { value, warning } = php::tempnam(hierarchy, &prefix[..end]);
            return match value {
                Some(file) => match scheme {
                    Some(s) => {
                        let mut out = s.to_vec();
                        out.extend_from_slice(b"://");
                        out.extend_from_slice(&file);
                        Ok(out)
                    }
                    None => Ok(file),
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
            let Boxed { value, warning } =
                php::fopen_exclusive(&tmp_file).ok_or_else(unsupported)?;
            if value {
                return Ok(tmp_file);
            }
            last_error = warning;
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
    /// `mkdir($dirs, $mode)` for several directories, each made
    /// recursively.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn mkdir_many(&self, dirs: &[&[u8]], mode: u32) -> Result<(), Error> {
        dirs.iter().try_for_each(|dir| self.mkdir(dir, mode))
    }

    /// `touch($files, $time, $atime)`: creates missing files and sets
    /// their modification time to `time` and access time to `atime` (or
    /// `time`), or both to now when `time` is `None`.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn touch(
        &self,
        files: &[&[u8]],
        time: Option<i64>,
        atime: Option<i64>,
    ) -> Result<(), Error> {
        for &file in files {
            local_only(file)?;
            let times = time.map(|time| (time, atime.unwrap_or(time)));
            let Boxed { value, warning } = php::touch(file, times);
            if !value {
                return Err(Error::io(
                    with_warning(quoted("Failed to touch \"", file, "\": "), warning),
                    Some(file),
                ));
            }
        }
        Ok(())
    }

    /// `chmod($files, $mode, $umask, true)`: each file's mode, then the
    /// entries of a directory that is not a link (`FilesystemIterator`),
    /// recursively.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn chmod_recursive(&self, files: &[&[u8]], mode: u32, umask: u32) -> Result<(), Error> {
        for &file in files {
            self.chmod(&[file], mode, umask)?;
            if fs::is_dir(file) && !fs::is_link(file) {
                let entries = filesystem_iterator(file)?;
                let entries: Vec<&[u8]> = entries.iter().map(Vec::as_slice).collect();
                self.chmod_recursive(&entries, mode, umask)?;
            }
        }
        Ok(())
    }

    /// `chown($files, $user, $recursive)`: the entries of a directory
    /// first when `recursive`, then the file (`lchown()` for a link).
    /// Unix only: elsewhere [`Class::Unsupported`].
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn chown(&self, files: &[&[u8]], user: Owner<'_>, recursive: bool) -> Result<(), Error> {
        change_owners(files, user, recursive, Ownership::User)
    }

    /// `chgrp($files, $group, $recursive)`: as [`Self::chown()`] for the
    /// group (`lchgrp()` for a link).
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn chgrp(&self, files: &[&[u8]], group: Owner<'_>, recursive: bool) -> Result<(), Error> {
        change_owners(files, group, recursive, Ownership::Group)
    }

    /// `readlink($path, true)`: the absolute, fully resolved path, or
    /// `None` when `path` does not exist.
    ///
    /// # Errors
    ///
    /// An `IOException` for a path longer than `PHP_MAXPATHLEN - 2`.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn readlink_canonical(&self, path: &[u8]) -> Result<Option<Vec<u8>>, Error> {
        if !self.exists(&[path])? {
            return Ok(None);
        }
        Ok(fs::realpath(path))
    }

    /// `appendToFile($filename, $content, $lock)`: creates the directory
    /// when it is missing, then appends (`FILE_APPEND`, and `LOCK_EX`
    /// when `lock`). A link is followed.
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
        let Boxed { value, warning } = php::file_put_contents_with(filename, content, true, lock);
        if value.is_none() {
            return Err(Error::io(
                with_warning(quoted("Failed to write file \"", filename, "\": "), warning),
                Some(filename),
            ));
        }
        Ok(())
    }
}

/// `chown()`/`chgrp()` of `files`, the entries of a directory first
/// when `recursive`.
fn change_owners(
    files: &[&[u8]],
    owner: Owner<'_>,
    recursive: bool,
    ownership: Ownership,
) -> Result<(), Error> {
    for &file in files {
        local_only(file)?;
        if recursive && fs::is_dir(file) && !fs::is_link(file) {
            let entries = filesystem_iterator(file)?;
            let entries: Vec<&[u8]> = entries.iter().map(Vec::as_slice).collect();
            change_owners(&entries, owner, true, ownership)?;
        }
        let Boxed { value, warning } = change_owner_of(file, owner, ownership)?;
        if !value {
            let prefix = if ownership == Ownership::Group {
                "Failed to chgrp file \""
            } else {
                "Failed to chown file \""
            };
            return Err(Error::io(
                with_warning(quoted(prefix, file, "\": "), warning),
                Some(file),
            ));
        }
    }
    Ok(())
}

/// `chown()`/`chgrp()` of one file, `lchown()`/`lchgrp()` for a link.
#[cfg(unix)]
#[expect(
    clippy::unnecessary_wraps,
    reason = "the same signature as on other systems, where it fails"
)]
fn change_owner_of(
    file: &[u8],
    owner: Owner<'_>,
    ownership: Ownership,
) -> Result<Boxed<bool>, Error> {
    Ok(php::change_owner(file, owner, ownership, fs::is_link(file)))
}

/// `chown()` and `chgrp()` are not ported off Unix.
#[cfg(not(unix))]
fn change_owner_of(_: &[u8], _: Owner<'_>, _: Ownership) -> Result<Boxed<bool>, Error> {
    Err(Error::new(
        Class::Unsupported,
        "chown() and chgrp() are ported on Unix only.",
    ))
}

/// `new FilesystemIterator($dir)`: the path names of the entries
/// (`SKIP_DOTS`), in the order the system lists them; PHP's
/// `UnexpectedValueException` when the directory cannot be opened.
fn filesystem_iterator(dir: &[u8]) -> Result<Vec<Vec<u8>>, Error> {
    let names = fs::read_dir(dir).map_err(|reason| {
        let mut message = quoted(
            "FilesystemIterator::__construct(",
            dir,
            "): Failed to open directory: ",
        );
        message.extend_from_slice(reason.as_bytes());
        Error::new(Class::Runtime, message)
    })?;
    Ok(names
        .iter()
        .map(|name| crate::links::join(dir, name))
        .collect())
}

/// `bin2hex(random_bytes(4))`.
fn random_hex() -> Vec<u8> {
    let mut bytes = [0u8; 4];
    if getrandom::fill(&mut bytes).is_err() {
        // no OS randomness: the clock; 'x+' refuses a taken name
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        bytes = nanos.to_le_bytes();
    }
    bytes
        .iter()
        .flat_map(|b| format!("{b:02x}").into_bytes())
        .collect()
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
            php::touch(target_file, Some((mtime, mtime)));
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
