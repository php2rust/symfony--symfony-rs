//! `Filesystem::doRemove()`: files, links and directories, a directory
//! under a reserved temporary name so that its own name is free at once.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/filesystem Filesystem.php

use symfony_finder::fs;

use crate::Error;
use crate::filesystem::{quoted, with_warning};
use crate::php::{self, Boxed};

/// The functions of PHP whose answers upstream's tests replace
/// (`Tests/Fixtures/remove_collision.php`).
trait Native {
    /// `random_bytes(2)`.
    fn random_bytes(&self) -> [u8; 2] {
        let mut bytes = [0u8; 2];
        if getrandom::fill(&mut bytes).is_err() {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.subsec_nanos());
            let [a, b, ..] = nanos.to_le_bytes();
            bytes = [a, b];
        }
        bytes
    }

    /// `realpath($path)`.
    fn realpath(&self, path: &[u8]) -> Option<Vec<u8>> {
        fs::realpath(path)
    }

    /// `iterator_to_array(new \FilesystemIterator($dir))`: the entries'
    /// names, or why the directory cannot be opened.
    fn entries(&self, dir: &[u8]) -> Result<Vec<Vec<u8>>, String> {
        fs::read_dir(dir)
    }
}

struct Php;

impl Native for Php {}

/// `doRemove($files)`: in reverse order.
pub(crate) fn remove(files: Vec<Vec<u8>>) -> Result<(), Error> {
    do_remove(&Php, files, false)
}

fn do_remove(native: &impl Native, files: Vec<Vec<u8>>, is_recursive: bool) -> Result<(), Error> {
    for mut file in files.into_iter().rev() {
        let link = rtrim_separators(&file);
        if fs::is_link(link) {
            file.truncate(link.len());
            // https://bugs.php.net/52176: on Windows a link to a
            // directory is removed with rmdir()
            let Boxed { value, warning } = php::unlink_boxed(&file);
            let removed = value || (cfg!(windows) && php::rmdir(&file).value);
            if !removed && fs::file_exists(&file) {
                return Err(failed("symlink", &file, warning));
            }
        } else if fs::is_dir(&file) {
            if is_recursive {
                remove_directory(native, &file, true)?;
            } else {
                remove_renamed(native, &file)?;
            }
        } else {
            let Boxed { value, warning } = php::unlink_boxed(&file);
            let denied = warning
                .as_deref()
                .is_some_and(|w| w.contains("Permission denied"));
            if !value && (denied || fs::file_exists(&file)) {
                return Err(failed("file", &file, warning));
            }
        }
    }
    Ok(())
}

/// `rtrim($file, '\\' === \DIRECTORY_SEPARATOR ? '/\\' : '/')`.
fn rtrim_separators(file: &[u8]) -> &[u8] {
    let end = file
        .iter()
        .rposition(|&c| c != b'/' && !(cfg!(windows) && c == b'\\'))
        .map_or(0, |i| i + 1);
    &file[..end]
}

fn failed(kind: &str, file: &[u8], reason: Option<String>) -> Error {
    let prefix = format!("Failed to remove {kind} \"");
    Error::io(with_warning(quoted(&prefix, file, "\": "), reason), None)
}

/// Removes a directory as `d` in a temporary directory beside it, or in
/// place when it cannot be renamed. It gets its name back on a failure.
fn remove_renamed(native: &impl Native, file: &[u8]) -> Result<(), Error> {
    let Some(tmp_dir) = reserve(native, file) else {
        return remove_directory(native, file, false);
    };
    let renamed = [&tmp_dir, b"/d".as_slice()].concat();
    let result = if php::rename(file, &renamed).value {
        remove_directory(native, &renamed, false).map_err(|e| {
            if php::rename(&renamed, file).value {
                Error::io(replace(e.message(), &renamed, file), None)
            } else {
                e
            }
        })
    } else {
        remove_directory(native, file, false)
    };
    php::rmdir(&tmp_dir);
    result
}

/// Makes a new directory beside `file` that no other removal uses, in ten
/// tries at most.
fn reserve(native: &impl Native, file: &[u8]) -> Option<Vec<u8>> {
    let real_path = native.realpath(file)?;
    let parent = fs::dirname(&real_path);
    (0..10).find_map(|_| {
        // Keep the temporary suffix within six characters to preserve room for descendant paths.
        let suffix = temporary_suffix(native.random_bytes());
        let tmp_name = [&parent, b"/.".as_slice(), &suffix].concat();
        php::mkdir(&tmp_name, 0o700).value.then_some(tmp_name)
    })
}

/// Removes a directory and what is in it. Inside a removal, a directory
/// that stays is the parent's failure.
fn remove_directory(native: &impl Native, dir: &[u8], is_recursive: bool) -> Result<(), Error> {
    let names = match native.entries(dir) {
        Ok(names) => names,
        // removed by someone else
        Err(_) if !fs::file_exists(dir) => return Ok(()),
        Err(reason) => {
            let reason = format!(
                "FilesystemIterator::__construct({}): Failed to open directory: {reason}",
                String::from_utf8_lossy(dir)
            );
            return Err(failed("directory", dir, Some(reason)));
        }
    };
    let children = names
        .iter()
        .map(|name| [dir, b"/", name].concat())
        .collect();
    do_remove(native, children, true)?;

    let Boxed { value, warning } = php::rmdir(dir);
    if !value && fs::file_exists(dir) && !is_recursive {
        return Err(failed("directory", dir, warning));
    }
    Ok(())
}

/// `str_replace($search, $replace, $subject)`.
fn replace(mut subject: &[u8], search: &[u8], with: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some(at) = subject.windows(search.len()).position(|w| w == search) {
        out.extend_from_slice(&subject[..at]);
        out.extend_from_slice(with);
        subject = &subject[at + search.len()..];
    }
    out.extend_from_slice(subject);
    out
}

/// `strtr(base64_encode($bytes), ['/' => '-', '+' => '_', '=' => ''])`.
fn temporary_suffix([a, b]: [u8; 2]) -> [u8; 3] {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-";
    [a >> 2, (a & 3) << 4 | b >> 4, (b & 15) << 2].map(|i| ALPHABET[usize::from(i)])
}

#[cfg(test)]
mod tests;
