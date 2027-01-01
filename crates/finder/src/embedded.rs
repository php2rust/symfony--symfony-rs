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
//! is 0. They are kept in
//! [`embedded_files`], which the Doctrine ports read too.
//!
//! Upstream: none

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::embedded_files;
pub use php2rs_compatibility_tools::embedded_files::{SCHEME, resolve};

use crate::fs::{S_IFDIR, S_IFREG, Stat, StreamWrapper, stream_wrapper_register};

static REGISTER: Once = Once::new();

struct Embedded;

impl StreamWrapper for Embedded {
    fn dir_opendir(&self, url: &[u8]) -> Option<Vec<Vec<u8>>> {
        embedded_files::read_dir(url)
    }

    fn url_stat(&self, url: &[u8]) -> Option<Stat> {
        if let Some(contents) = embedded_files::read(url) {
            return Some(Stat {
                mode: S_IFREG | 0o444,
                size: i64::try_from(contents.len()).unwrap_or(i64::MAX),
                ..Stat::default()
            });
        }
        embedded_files::is_dir(url).then(|| Stat {
            mode: S_IFDIR | 0o555,
            ..Stat::default()
        })
    }

    fn read(&self, url: &[u8]) -> Option<Vec<u8>> {
        embedded_files::read(url)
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
    embedded_files::embed(path, contents)
}
