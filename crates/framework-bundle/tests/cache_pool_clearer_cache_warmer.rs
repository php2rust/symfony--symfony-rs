//! `CachePoolClearerCacheWarmer`: upstream tests it only through
//! functional kernels; these pin `warmUp()` (the pools the clearer has are
//! cleared, unknown names skipped, nothing to preload), `isOptional()`
//! and the constructor's type check.
//!
//! Upstream: none

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::value::{PhpObject, Thrown};
use php_value::{PhpArray, Value, php_array};
use symfony_framework_bundle::cache_warmer::CachePoolClearerCacheWarmer;
use symfony_http_kernel::cache_clearer::Psr6CacheClearer;

/// A pool whose `clear()` calls are counted.
#[derive(Debug)]
struct Pool(Arc<AtomicUsize>);

impl PhpObject for Pool {
    fn class(&self) -> &'static str {
        "Pool"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("clear").then(|| {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(Value::Bool(true))
        })
    }
}

fn pool() -> (Value, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    (Value::new_object(Pool(calls.clone())), calls)
}

#[test]
fn warm_up_clears_the_named_pools_the_clearer_has() {
    let (validator, validator_calls) = pool();
    let (system, system_calls) = pool();
    let clearer = Value::new_object(Psr6CacheClearer::new(php_array![
        "cache.validator" => validator,
        "cache.system" => system,
    ]));
    let warmer = CachePoolClearerCacheWarmer::new(
        clearer,
        vec!["cache.validator".to_owned(), "cache.serializer".to_owned()],
    )
    .unwrap();

    assert_eq!(
        warmer.warm_up("/cache", None).unwrap(),
        Vec::<String>::new()
    );
    assert_eq!(validator_calls.load(Ordering::SeqCst), 1);
    assert_eq!(system_calls.load(Ordering::SeqCst), 0);
    assert!(!CachePoolClearerCacheWarmer::is_optional());
}

#[test]
fn the_pool_clearer_must_be_a_psr6_cache_clearer() {
    let error = CachePoolClearerCacheWarmer::new(Value::Null, Vec::new()).unwrap_err();

    assert_eq!(error.class, "TypeError");
    // PHP adds ", called in <file> on line <n>", which Rust has not.
    assert_eq!(
        error.message.to_string_lossy(),
        "Symfony\\Bundle\\FrameworkBundle\\CacheWarmer\\CachePoolClearerCacheWarmer::__construct(): Argument #1 ($poolClearer) must be of type Symfony\\Component\\HttpKernel\\CacheClearer\\Psr6CacheClearer, null given"
    );
}
