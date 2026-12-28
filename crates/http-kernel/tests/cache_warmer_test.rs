//! Port of Symfony\Component\HttpKernel\Tests\CacheWarmer\CacheWarmerTest.php,
//! with its `TestCacheWarmer`.
//!
//! Each test has its own temporary file (PHP's share one, made before the
//! class's tests run).
//!
//! Upstream: symfony/http-kernel Tests/CacheWarmer/CacheWarmerTest.php

use php2rs_rustfony_http_kernel::cache_warmer::write_cache_file;
use php2rs_rustfony_http_kernel::exception::{Throwable, instance_of};
use symfony_filesystem::php as fsphp;

/// `TestCacheWarmer`: `warmUp()` writes `content` to its file.
struct TestCacheWarmer {
    file: Vec<u8>,
}

impl TestCacheWarmer {
    fn new(file: &[u8]) -> Self {
        Self {
            file: file.to_vec(),
        }
    }

    fn warm_up(&self, _cache_dir: &[u8]) -> Result<Vec<String>, Throwable> {
        write_cache_file(&self.file, b"content")?;

        Ok(Vec::new())
    }
}

/// `tempnam(sys_get_temp_dir(), 'sf_cache_warmer_dir')`, removed at the
/// end.
struct CacheFile(Vec<u8>);

impl CacheFile {
    fn new() -> Self {
        Self(
            fsphp::tempnam(
                std::env::temp_dir().to_string_lossy().as_bytes(),
                b"sf_cache_warmer_dir",
            )
            .value
            .unwrap(),
        )
    }
}

impl Drop for CacheFile {
    fn drop(&mut self) {
        fsphp::unlink(&self.0);
    }
}

#[test]
fn testWriteCacheFileCreatesTheFile() {
    let cache_file = CacheFile::new();
    let warmer = TestCacheWarmer::new(&cache_file.0);
    warmer
        .warm_up(&php2rs_compatibility_tools::value::path::dirname(
            &cache_file.0,
        ))
        .unwrap();

    assert!(
        php2rs_compatibility_tools::value::path::to_path(&cache_file.0)
            .unwrap()
            .exists()
    );
    assert_eq!(
        b"content".to_vec(),
        std::fs::read(php2rs_compatibility_tools::value::path::to_path(&cache_file.0).unwrap())
            .unwrap()
    );
}

#[test]
fn testWriteNonWritableCacheFileThrowsARuntimeException() {
    let non_writable_file = b"/this/file/is/very/probably/not/writable";
    let warmer = TestCacheWarmer::new(non_writable_file);
    let error = warmer
        .warm_up(&php2rs_compatibility_tools::value::path::dirname(
            non_writable_file,
        ))
        .unwrap_err();
    assert!(instance_of(&*error, "RuntimeException"));
}
