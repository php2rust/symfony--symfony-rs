//! Psr16CacheProxyTest.php at symfony/cache: the test the class declares
//! (the cache/integration-tests `SimpleCacheTest` ones it inherits are not
//! in the manifest).
//!
//! Upstream: symfony/cache Tests/Psr16CacheProxyTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_cache::psr16_cache::Psr16Cache;
use php2rs_rustfony_cache::{ArrayAdapter, ProxyAdapter};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use psr_simple_cache::CacheInterface;
use symfony_cache_contracts::NamespacedPoolInterface;

#[test]
fn testProxy() {
    let pool = Arc::new(ArrayAdapter::new());
    let cache = Psr16Cache::new(Arc::new(
        ProxyAdapter::new(
            Arc::clone(&pool) as Arc<dyn php2rs_rustfony_cache::AdapterInterface>,
            b"my-namespace",
            0,
        )
        .unwrap(),
    ));

    assert!(
        cache
            .get(b"some-key", Value::Null)
            .unwrap()
            .identical(&Value::Null)
    );
    assert!(
        cache
            .set(b"some-other-key", Value::from("value"), None)
            .unwrap()
    );

    let item = pool
        .with_sub_namespace(b"my-namespace")
        .unwrap()
        .get_item(b"some-other-key")
        .unwrap();
    assert!(item.is_hit());
    assert!(item.get().identical(&Value::from("value")));
}
