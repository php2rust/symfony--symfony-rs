//! Port of Symfony\Component\HttpKernel\Tests\CacheClearer\Psr6CacheClearerTest.php.
//!
//! Upstream: symfony/http-kernel Tests/CacheClearer/Psr6CacheClearerTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_http_kernel::cache_clearer::Psr6CacheClearer;

use crate::method_mock::{MethodMock, once};

const CACHE_ITEM_POOL_INTERFACE: &str = "Psr\\Cache\\CacheItemPoolInterface";

#[test]
fn testClearPoolsInjectedInConstructor() {
    let (pool, calls) = MethodMock::create(CACHE_ITEM_POOL_INTERFACE, "clear", Value::Null);

    Psr6CacheClearer::new(php_array!["pool" => pool])
        .clear("")
        .unwrap();

    assert!(once(&calls));
}

#[test]
fn testClearPool() {
    let (pool, calls) = MethodMock::create(CACHE_ITEM_POOL_INTERFACE, "clear", Value::Bool(true));

    let cleared = Psr6CacheClearer::new(php_array!["pool" => pool])
        .clear_pool("pool")
        .unwrap();

    assert_eq!(cleared, Value::Bool(true));
    assert!(once(&calls));
}

#[test]
fn testClearPoolThrowsExceptionOnUnreferencedPool() {
    let error = Psr6CacheClearer::default()
        .clear_pool("unknown")
        .unwrap_err();

    assert_eq!(error.class, "InvalidArgumentException");
    assert!(
        error
            .message
            .to_string_lossy()
            .contains("Cache pool not found: \"unknown\"")
    );
}
