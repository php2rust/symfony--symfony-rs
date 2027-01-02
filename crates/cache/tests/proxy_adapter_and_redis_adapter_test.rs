//! ProxyAdapterAndRedisAdapterTest.php at symfony/cache: `new
//! ProxyAdapter(new RedisAdapter($redis, $namespace, 100), 'ProxyNS',
//! $defaultLifetime)` over `createConnection('redis://'.REDIS_HOST)`,
//! with the AdapterTestCase.php tests it inherits (`adapter_test_case`).
//! The tests skip without a Redis server, as in `redis_adapter_test`.
//!
//! Upstream: symfony/cache Tests/Adapter/ProxyAdapterAndRedisAdapterTest.php Tests/Adapter/AbstractRedisAdapterTestCase.php Tests/Adapter/AdapterTestCase.php

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::ProxyAdapter;
use php2rs_rustfony_cache::redis_adapter::RedisAdapter;
use php2rs_rustfony_cache::redis_trait::{self, RedisConnection};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};

use crate::adapter_test_case as cases;
use crate::redis_adapter_test::{namespace, redis_available, redis_host};

/// `self::$redis`: `createConnection('redis://'.REDIS_HOST)`.
fn shared_redis() -> RedisConnection {
    static REDIS: OnceLock<RedisConnection> = OnceLock::new();
    REDIS
        .get_or_init(|| {
            redis_trait::create_connection(&format!("redis://{}", redis_host()), &PhpArray::new())
                .unwrap()
        })
        .clone()
}

fn create(redis: RedisConnection, dir: &[u8], default_lifetime: i64) -> ProxyAdapter {
    let inner = RedisAdapter::create(
        redis,
        &namespace(
            "Symfony.Component.Cache.Tests.Adapter.ProxyAdapterAndRedisAdapterTest",
            dir,
        ),
        100,
        None,
    )
    .unwrap();
    ProxyAdapter::new(Arc::new(inner), b"ProxyNS", default_lifetime).unwrap()
}

/// `createCachePool($defaultLifetime)`.
struct Case;

impl cases::Case for Case {
    type Pool = ProxyAdapter;

    const LABEL: &'static str = "proxy-redis";
    const TIME_SENSITIVE: bool = false;

    fn create(dir: &[u8], default_lifetime: i64) -> ProxyAdapter {
        create(shared_redis(), dir, default_lifetime)
    }
}

#[test]
fn testGet() {
    if !redis_available() {
        return;
    }
    cases::test_get::<Case>();
}

#[test]
fn testRecursiveGet() {
    if !redis_available() {
        return;
    }
    cases::test_recursive_get::<Case>();
}

#[test]
fn testDontSaveWhenAskedNotTo() {
    if !redis_available() {
        return;
    }
    cases::test_dont_save_when_asked_not_to::<Case>();
}

#[test]
fn testGetMetadata() {
    if !redis_available() {
        return;
    }
    cases::test_get_metadata::<Case>();
}

#[test]
fn testGetReportsFailedSaves() {
    if !redis_available() {
        return;
    }
    cases::test_get_reports_failed_saves::<Case>();
}

#[test]
fn testNotUnserializable() {
    if !redis_available() {
        return;
    }
    cases::test_not_unserializable::<Case>();
}

#[test]
fn testClearPrefix() {
    if !redis_available() {
        return;
    }
    cases::test_clear_prefix::<Case>();
}

#[test]
fn testClearPrefixWithUnderscore() {
    if !redis_available() {
        return;
    }
    cases::test_clear_prefix_with_underscore::<Case>();
}

#[test]
fn testClearWithInvalidPrefix() {
    if !redis_available() {
        return;
    }
    cases::test_clear_with_invalid_prefix::<Case>();
}

#[test]
fn testWeirdDataMatchingMetadataWrappedValues() {
    if !redis_available() {
        return;
    }
    cases::test_weird_data_matching_metadata_wrapped_values::<Case>();
}

#[test]
fn testInvalidKeyWithoutAssertions() {
    if !redis_available() {
        return;
    }
    cases::test_invalid_key_without_assertions::<Case>();
}

#[test]
fn testNullByteInKey() {
    if !redis_available() {
        return;
    }
    cases::test_null_byte_in_key::<Case>();
}

#[test]
fn testNumericKeysWorkAfterMemoryLeakPrevention() {
    if !redis_available() {
        return;
    }
    cases::test_numeric_keys_work_after_memory_leak_prevention::<Case>();
}

#[test]
fn testErrorsDontInvalidate() {
    if !redis_available() {
        return;
    }
    cases::test_errors_dont_invalidate::<Case>();
}

#[test]
fn testNamespaces() {
    if !redis_available() {
        return;
    }
    cases::test_namespaces::<Case>();
}

#[test]
fn testDeleteItemsKeepsDeferredItemsWhenAKeyIsInvalid() {
    if !redis_available() {
        return;
    }
    cases::test_delete_items_keeps_deferred_items_when_a_key_is_invalid::<Case>();
}

#[test]
fn testExpiration() {
    if !redis_available() {
        return;
    }
    cases::test_expiration::<Case>();
}

#[test]
fn testDefaultLifeTime() {
    if !redis_available() {
        return;
    }
    cases::test_default_life_time::<Case>();
}

/// `AbstractRedisAdapterTestCase::testClearWithPrefix`.
#[test]
fn testClearWithPrefix() {
    if !redis_available() {
        return;
    }
    let cache = cases::create_cache_pool::<Case>("testClearWithPrefix");

    let mut item = cache.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    cache.save(&item);
    assert!(cache.has_item(b"foo").unwrap());

    cache.clear();
    assert!(!cache.has_item(b"foo").unwrap());
}

#[test]
fn testSaveItemPermanently() {
    if !redis_available() {
        return;
    }
    let pool = cases::create_cache_pool_with::<Case>("testSaveItemPermanently", 1);
    let cache = &pool.cache;
    cache.clear();
    let value = Value::Int(i64::from(std::process::id()) * 7919);
    let mut item = cache.get_item(b"foo").unwrap();
    item.set_expiry(Some(0.0));
    item.set(value.clone());
    cache.save(&item);
    let mut item = cache.get_item(b"bar").unwrap();
    // `$item->expiry = 0.0`: the same float in Rust
    item.set_expiry(Some(0.0));
    item.set(value.clone());
    cache.save(&item);
    let mut item = cache.get_item(b"baz").unwrap();
    item.set(value.clone());
    cache.save(&item);

    // $this->cache is the pool of setUp(), with the default lifetime
    let other = cases::create_cache_pool::<Case>("testSaveItemPermanently");
    assert_eq!(value, other.get_item(b"foo").unwrap().get());
    assert_eq!(value, other.get_item(b"bar").unwrap().get());
    assert_eq!(value, other.get_item(b"baz").unwrap().get());

    std::thread::sleep(std::time::Duration::from_millis(1100));
    assert_eq!(value, other.get_item(b"foo").unwrap().get());
    assert_eq!(value, other.get_item(b"bar").unwrap().get());
    assert!(!other.get_item(b"baz").unwrap().is_hit());
}
