//! Port of Symfony\Component\HttpKernel\CacheWarmer\CacheWarmer.php: the
//! `writeCacheFile()` its subclasses use.
//!
//! Upstream: symfony/http-kernel CacheWarmer/CacheWarmer.php

use symfony_filesystem::php as fsphp;

use crate::exception::{PhpClass, PhpException, Throwable};

/// `writeCacheFile($file, $content)`: the content written to a temporary
/// file beside `file` (PHP's `tempnam()`, which falls back to the system's
/// temporary directory), then renamed to `file`, with mode `0666 & ~umask`.
///
/// # Errors
///
/// The `\RuntimeException` when the file could not be written.
pub fn write_cache_file(file: &[u8], content: &[u8]) -> Result<(), Throwable> {
    let dir = php2rs_compatibility_tools::value::path::dirname(file);
    if let Some(tmp_file) = fsphp::tempnam(
        &dir,
        php2rs_compatibility_tools::value::path::basename(file),
    )
    .value
        && fsphp::file_put_contents(&tmp_file, content).value.is_some()
        && fsphp::rename(&tmp_file, file).value
    {
        let _ = fsphp::chmod(file, 0o666 & !fsphp::umask());
        return Ok(());
    }

    Err(PhpException::new(
        PhpClass::RuntimeException,
        format!(
            "Failed to write cache file \"{}\".",
            String::from_utf8_lossy(file)
        ),
    )
    .throwable())
}
