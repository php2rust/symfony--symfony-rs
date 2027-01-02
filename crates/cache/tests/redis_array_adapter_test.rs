//! RedisArrayAdapterTest.php at symfony/cache: `new RedisAdapter($redis,
//! $namespace, $defaultLifetime)` over `new \RedisArray([REDIS_HOST],
//! ['lazy_connect' => true])` with the `Redis::OPT_PREFIX` `prefix_`, with
//! the AdapterTestCase.php tests it inherits (`adapter_test_case`). The
//! tests skip without a Redis server, as in `redis_adapter_test`.
//!
//! Upstream: symfony/cache Tests/Adapter/RedisArrayAdapterTest.php Tests/Adapter/AbstractRedisAdapterTestCase.php Tests/Adapter/AdapterTestCase.php

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_cache::php_redis;
use php2rs_rustfony_cache::redis_adapter::RedisAdapter;
use php2rs_rustfony_cache::redis_trait::{self, RedisArray, RedisConnection};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};

use crate::adapter_test_case as cases;
use crate::redis_adapter_test::{
    delete_items_when_key_holds_another_type, namespace, redis_available, redis_host,
};

/// `new \RedisArray([getenv('REDIS_HOST')], ['lazy_connect' => true])`
/// with `setOption(\Redis::OPT_PREFIX, 'prefix_')`.
pub fn redis_array() -> RedisConnection {
    let redis = RedisConnection::Array(Arc::new(RedisArray::new(
        vec![redis_host()],
        0.0,
        0.0,
        None,
    )));
    assert!(redis.set_option(php_redis::OPT_PREFIX, &Value::from("prefix_")));
    redis
}

/// `self::$redis`.
pub fn shared_redis_array() -> RedisConnection {
    static REDIS: OnceLock<RedisConnection> = OnceLock::new();
    REDIS.get_or_init(redis_array).clone()
}

/// The namespace of upstream's pools.
const CLASS: &str = "Symfony.Component.Cache.Tests.Adapter.RedisArrayAdapterTest";

/// `createCachePool($defaultLifetime)`.
struct Case;

impl cases::Case for Case {
    type Pool = RedisAdapter;

    const LABEL: &'static str = "redis-array";
    const TIME_SENSITIVE: bool = false;

    fn create(dir: &[u8], default_lifetime: i64) -> RedisAdapter {
        let redis = shared_redis_array();
        assert_eq!(redis_trait::REDIS_ARRAY_CLASS, redis.class());
        RedisAdapter::create(redis, &namespace(CLASS, dir), default_lifetime, None).unwrap()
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
fn testDeleteItemsWhenKeyHoldsAnotherType() {
    if !redis_available() {
        return;
    }
    delete_items_when_key_holds_another_type::<Case>(CLASS, &shared_redis_array());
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

/// `AbstractRedisAdapterTestCase::testClearWithPrefix`.
#[test]
fn testClearWithPrefix() {
    if !redis_available() {
        return;
    }
    let cache = RedisAdapter::create(
        shared_redis_array(),
        format!("{CLASS}.testClearWithPrefix").as_bytes(),
        0,
        None,
    )
    .unwrap();

    let mut item = cache.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    cache.save(&item);
    assert!(cache.has_item(b"foo").unwrap());

    cache.clear();
    assert!(!cache.has_item(b"foo").unwrap());
}
