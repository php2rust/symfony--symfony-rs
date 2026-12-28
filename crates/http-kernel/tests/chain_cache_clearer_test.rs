//! Port of Symfony\Component\HttpKernel\Tests\CacheClearer\ChainCacheClearerTest.php.
//!
//! Upstream: symfony/http-kernel Tests/CacheClearer/ChainCacheClearerTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_http_kernel::cache_clearer::{CACHE_CLEARER_INTERFACE, ChainCacheClearer};

use crate::method_mock::{MethodMock, once};

/// `tempnam(sys_get_temp_dir(), 'sf_cache_clearer_dir')`, removed when
/// dropped (`setUpBeforeClass()`, `tearDownAfterClass()`).
struct CacheDir(std::path::PathBuf);

impl CacheDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("sf_cache_clearer_dir{}", std::process::id()));
        std::fs::write(&path, b"").unwrap();
        Self(path)
    }
}

impl Drop for CacheDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn testInjectClearersInConstructor() {
    let cache_dir = CacheDir::new();
    let (clearer, calls) = MethodMock::create(CACHE_CLEARER_INTERFACE, "clear", Value::Null);

    let chain_clearer = ChainCacheClearer::new(Value::Array(php_array![clearer]));
    chain_clearer.clear(&cache_dir.0.to_string_lossy()).unwrap();

    assert!(once(&calls));
}
