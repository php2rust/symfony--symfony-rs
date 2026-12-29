//! Port of Symfony\Component\Mime\FileinfoMimeTypeGuesser.php: the MIME
//! type that PHP's `finfo` (the libmagic copy in ext/fileinfo) gives.
//!
//! PHP's libmagic is not in this port. The crate
//! `php2rs-rustfony-fileinfo` does its work with `pure-magic`, a libmagic written in safe Rust, and the rules of the
//! `file` version that PHP 8.4 contains (PLAN.md decision 18). Recorded PHP
//! 8.4 answers (`tests/data/fileinfo.json`, `tests/data/fileinfo_text.tsv`)
//! show where the two differ.
//!
//! As libmagic, only the file's bytes are read (up to the first 7 MiB), not
//! its name and extension.
//!
//! Upstream's `finfo` cache is one rule database per process, loaded on
//! first use. A load failure is upstream's `RuntimeException`. A file that
//! cannot be read after the `is_readable()` check gives `None`, as
//! `$finfo->file()` returns `false` there.
//!
//! Not ported: the `$magicFile` constructor parameter (a compiled
//! libmagic `.mgc` file, which `pure-magic` does not read), and paths
//! through a stream wrapper (`Class::NotPorted`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime FileinfoMimeTypeGuesser.php

use symfony_finder::fs;

use crate::exception::{Class, Error, Result};
use crate::mime_types::MimeTypeGuesser;

const CLASS: &str = "Symfony\\Component\\Mime\\FileinfoMimeTypeGuesser";

/// `new FileinfoMimeTypeGuesser()`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileinfoMimeTypeGuesser;

#[cfg(unix)]
fn open(path: &[u8]) -> std::io::Result<std::fs::File> {
    use std::os::unix::ffi::OsStrExt;
    std::fs::File::open(std::ffi::OsStr::new(std::ffi::OsStr::from_bytes(path)))
}

#[cfg(not(unix))]
fn open(path: &[u8]) -> std::io::Result<std::fs::File> {
    let path = std::str::from_utf8(path)
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "not UTF-8"))?;
    std::fs::File::open(path)
}

/// `file://` names a local file, as for `is_file()`.
fn local(path: &[u8]) -> &[u8] {
    match fs::scheme(path) {
        Some(scheme) if scheme.eq_ignore_ascii_case(b"file") => &path[7..],
        _ => path,
    }
}

/// A MIME type written twice in a row (`a/ba/b`) is written once.
fn undouble(mime_type: String) -> String {
    let half = mime_type.len() / 2;
    if mime_type.len().is_multiple_of(2)
        && mime_type.is_char_boundary(half)
        && mime_type[..half] == mime_type[half..]
    {
        mime_type[..half].to_string()
    } else {
        mime_type
    }
}

impl FileinfoMimeTypeGuesser {
    /// `new FileinfoMimeTypeGuesser()`: libmagic's own rules.
    pub fn new() -> Self {
        Self
    }
}

impl MimeTypeGuesser for FileinfoMimeTypeGuesser {
    /// `function_exists('finfo_open')`: the rules are part of this crate.
    fn is_guesser_supported(&self) -> bool {
        true
    }

    fn guess_mime_type(&self, path: &[u8]) -> Result<Option<String>> {
        if !fs::is_file(path) || !fs::is_readable(path) {
            return Err(Error::new(
                Class::InvalidArgument,
                format!(
                    "The \"{}\" file does not exist or is not readable.",
                    String::from_utf8_lossy(path)
                ),
            ));
        }
        if !self.is_guesser_supported() {
            return Err(Error::new(
                Class::Logic,
                format!("The \"{CLASS}\" guesser is not supported."),
            ));
        }
        if fs::is_url(path) {
            return Err(Error::new(
                Class::NotPorted,
                format!(
                    "FileinfoMimeTypeGuesser on a stream wrapper path \"{}\"",
                    String::from_utf8_lossy(path)
                ),
            ));
        }
        let mime_type = open(local(path))
            .ok()
            .and_then(php2rs_rustfony_fileinfo::mime_type);
        // `?: null`: an empty answer is null
        Ok(mime_type.filter(|m| !m.is_empty()).map(undouble))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_a_doubled_type_once() {
        assert_eq!(undouble("a/ba/b".into()), "a/b");
        assert_eq!(undouble("a/b".into()), "a/b");
        assert_eq!(undouble("ab".into()), "ab");
        assert_eq!(undouble("aa".into()), "a");
        assert_eq!(undouble("éé".into()), "é");
    }
}
