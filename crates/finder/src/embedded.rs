//! Files compiled into the program, served under `vendor://` by a
//! stream wrapper, as a phar serves the files packed in it.
//!
//! A PHP application finds its packages' own files (a bundle's
//! `Resources/config/services.php`, its directory for `getPath()`) on
//! disk in `vendor/`. A converted application has no `vendor/`: each
//! crate that ports such a file embeds its path here, and the code that
//! PHP runs on it (`file_exists()`, `is_file()`, `stat()`, a
//! `FileLocator`, a `FileResource`) finds it through the
//! [`fs`](crate::fs) layer, as PHP finds a file in a phar. A ported PHP
//! file's contents are its Rust port, registered with the loader that
//! runs it; what is embedded here is only its presence (and any text a
//! caller gives). Embedded files never change: their modification time
//! is 0.
//!
//! Upstream: none

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock, Once, RwLock};

use crate::fs::{S_IFDIR, S_IFREG, Stat, StreamWrapper, stream_wrapper_register};

/// The scheme the embedded files are served under.
pub const SCHEME: &str = "vendor";

const PREFIX: &[u8] = b"vendor://";

static FILES: LazyLock<RwLock<BTreeMap<Vec<u8>, Vec<u8>>>> =
    LazyLock::new(|| RwLock::new(BTreeMap::new()));

static REGISTER: Once = Once::new();

struct Embedded;

/// The path below `vendor://`, without a trailing `/`, with its `.` and
/// `..` segments resolved, as the phar wrapper resolves them.
fn relative(url: &[u8]) -> Option<Vec<u8>> {
    if url.len() < PREFIX.len() || !url[..PREFIX.len()].eq_ignore_ascii_case(PREFIX) {
        return None;
    }
    let mut segments: Vec<&[u8]> = Vec::new();
    for segment in url[PREFIX.len()..].split(|&b| b == b'/') {
        match segment {
            b"" | b"." => {}
            b".." => {
                segments.pop();
            }
            _ => segments.push(segment),
        }
    }
    Some(segments.join(&b'/'))
}

/// The URL of the embedded file or directory `url` names, with its `.`
/// and `..` segments resolved and no trailing `/`; any other path is
/// returned as it is. Code that keys a registry by path (a loader's
/// ported files) uses it so that `vendor://a/src/../config/x.php` and
/// `vendor://a/config/x.php` are one file, as they are to PHP.
#[must_use]
pub fn resolve(url: &str) -> String {
    match relative(url.as_bytes()) {
        Some(path) => format!("{SCHEME}://{}", String::from_utf8_lossy(&path)),
        None => url.to_owned(),
    }
}

fn files() -> std::sync::RwLockReadGuard<'static, BTreeMap<Vec<u8>, Vec<u8>>> {
    FILES
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The files and directories directly in `dir` (`""` is the root).
fn entries(dir: &[u8]) -> Option<Vec<Vec<u8>>> {
    let mut prefix = dir.to_vec();
    if !prefix.is_empty() {
        prefix.push(b'/');
    }
    let mut names: Vec<Vec<u8>> = Vec::new();
    // The paths are sorted, so those of a directory are together.
    for (path, _) in files().range(prefix.clone()..) {
        let Some(rest) = path.strip_prefix(prefix.as_slice()) else {
            break;
        };
        let name = rest.split(|c| *c == b'/').next().unwrap_or_default();
        if !name.is_empty() && names.last().is_none_or(|n| n != name) {
            names.push(name.to_vec());
        }
    }
    (!names.is_empty() || dir.is_empty()).then_some(names)
}

impl StreamWrapper for Embedded {
    fn dir_opendir(&self, url: &[u8]) -> Option<Vec<Vec<u8>>> {
        let dir = relative(url)?;
        if files().contains_key(&dir) {
            return None;
        }
        entries(&dir)
    }

    fn url_stat(&self, url: &[u8]) -> Option<Stat> {
        let path = relative(url)?;
        if let Some(contents) = files().get(&path) {
            return Some(Stat {
                mode: S_IFREG | 0o444,
                size: i64::try_from(contents.len()).unwrap_or(i64::MAX),
                ..Stat::default()
            });
        }
        entries(&path).map(|_| Stat {
            mode: S_IFDIR | 0o555,
            ..Stat::default()
        })
    }

    fn read(&self, url: &[u8]) -> Option<Vec<u8>> {
        files().get(&relative(url)?).cloned()
    }
}

/// Embeds the file `path` (relative, `/`-separated, such as
/// `symfony/dependency-injection/Kernel/ServicesBundle.php`) with
/// `contents`, and returns its URL (`vendor://` + `path`). Embedding a
/// path again replaces its contents.
pub fn embed(path: &str, contents: &[u8]) -> String {
    REGISTER.call_once(|| {
        stream_wrapper_register(SCHEME, Arc::new(Embedded));
    });
    let path = path.trim_matches('/');
    FILES
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(path.as_bytes().to_vec(), contents.to_vec());
    format!("{SCHEME}://{path}")
}
