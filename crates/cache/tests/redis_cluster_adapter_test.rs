//! RedisClusterAdapterTest.php at symfony/cache: `new RedisAdapter($redis,
//! $namespace, $defaultLifetime)` over the `RedisClusterProxy` of
//! `createConnection()` with the hosts of `REDIS_CLUSTER_HOSTS` and
//! `Redis::OPT_PREFIX` set, with the tests of
//! AbstractRedisAdapterTestCase.php and AdapterTestCase.php
//! (`adapter_test_case`). The tests skip without `REDIS_CLUSTER_HOSTS`.
//!
//! Upstream: symfony/cache Tests/Adapter/RedisClusterAdapterTest.php Tests/Adapter/AbstractRedisAdapterTestCase.php Tests/Adapter/AdapterTestCase.php

use std::sync::OnceLock;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::exception::Exception;
use php2rs_rustfony_cache::php_redis;
use php2rs_rustfony_cache::php_redis_cluster::REDIS_CLUSTER_PROXY_CLASS;
use php2rs_rustfony_cache::redis_adapter::RedisAdapter;
use php2rs_rustfony_cache::redis_trait::{self, RedisConnection};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};

use crate::adapter_test_case as cases;
use crate::redis_adapter_test::{delete_items_when_key_holds_another_type, namespace, options};

/// The namespace of upstream's pools.
const CLASS: &str = "Symfony.Component.Cache.Tests.Adapter.RedisClusterAdapterTest";

/// `createCachePool($defaultLifetime, $testMethod)`.
struct Case;

impl cases::Case for Case {
    type Pool = RedisAdapter;

    const LABEL: &'static str = "redis-cluster";
    const TIME_SENSITIVE: bool = false;

    fn create(dir: &[u8], default_lifetime: i64) -> RedisAdapter {
        let redis = shared_cluster();
        // assertInstanceOf(RedisClusterProxy::class, self::$redis)
        assert_eq!(REDIS_CLUSTER_PROXY_CLASS, redis.class());
        RedisAdapter::create(redis, &namespace(CLASS, dir), default_lifetime, None).unwrap()
    }
}

#[test]
fn testGet() {
    if cluster_hosts().is_none() {
        return;
    }
    cases::test_get::<Case>();
}

#[test]
fn testRecursiveGet() {
    if cluster_hosts().is_none() {
        return;
    }
    cases::test_recursive_get::<Case>();
}

#[test]
fn testDontSaveWhenAskedNotTo() {
    if cluster_hosts().is_none() {
        return;
    }
    cases::test_dont_save_when_asked_not_to::<Case>();
}

#[test]
fn testGetMetadata() {
    if cluster_hosts().is_none() {
        return;
    }
    cases::test_get_metadata::<Case>();
}

#[test]
fn testGetReportsFailedSaves() {
    if cluster_hosts().is_none() {
        return;
    }
    cases::test_get_reports_failed_saves::<Case>();
}

#[test]
fn testNotUnserializable() {
    if cluster_hosts().is_none() {
        return;
    }
    cases::test_not_unserializable::<Case>();
}

#[test]
fn testClearPrefix() {
    if cluster_hosts().is_none() {
        return;
    }
    cases::test_clear_prefix::<Case>();
}

#[test]
fn testClearPrefixWithUnderscore() {
    if cluster_hosts().is_none() {
        return;
    }
    cases::test_clear_prefix_with_underscore::<Case>();
}

#[test]
fn testClearWithInvalidPrefix() {
    if cluster_hosts().is_none() {
        return;
    }
    cases::test_clear_with_invalid_prefix::<Case>();
}

#[test]
fn testWeirdDataMatchingMetadataWrappedValues() {
    if cluster_hosts().is_none() {
        return;
    }
    cases::test_weird_data_matching_metadata_wrapped_values::<Case>();
}

#[test]
fn testInvalidKeyWithoutAssertions() {
    if cluster_hosts().is_none() {
        return;
    }
    cases::test_invalid_key_without_assertions::<Case>();
}

#[test]
fn testDeleteItemsWhenKeyHoldsAnotherType() {
    if cluster_hosts().is_none() {
        return;
    }
    delete_items_when_key_holds_another_type::<Case>(CLASS, &shared_cluster());
}

#[test]
fn testNullByteInKey() {
    if cluster_hosts().is_none() {
        return;
    }
    cases::test_null_byte_in_key::<Case>();
}

#[test]
fn testNumericKeysWorkAfterMemoryLeakPrevention() {
    if cluster_hosts().is_none() {
        return;
    }
    cases::test_numeric_keys_work_after_memory_leak_prevention::<Case>();
}

#[test]
fn testErrorsDontInvalidate() {
    if cluster_hosts().is_none() {
        return;
    }
    cases::test_errors_dont_invalidate::<Case>();
}

#[test]
fn testNamespaces() {
    if cluster_hosts().is_none() {
        return;
    }
    cases::test_namespaces::<Case>();
}

#[test]
fn testDeleteItemsKeepsDeferredItemsWhenAKeyIsInvalid() {
    if cluster_hosts().is_none() {
        return;
    }
    cases::test_delete_items_keeps_deferred_items_when_a_key_is_invalid::<Case>();
}

/// `testClearWithPrefix()` of AbstractRedisAdapterTestCase.php: upstream
/// sets `Redis::SCAN_PREFIX` on the shared connection for this test; here
/// the test has a connection of its own (the other tests run at the same
/// time).
#[test]
fn testClearWithPrefix() {
    if cluster_hosts().is_none() {
        return;
    }
    let redis = shared_cluster_with_options();
    redis.set_option(php_redis::OPT_SCAN, &Value::Int(php_redis::SCAN_PREFIX));
    let cache =
        RedisAdapter::create(redis, &namespace(CLASS, b"testClearWithPrefix"), 0, None).unwrap();

    let mut item = cache.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    cache.save(&item);
    assert!(cache.has_item(b"foo").unwrap());

    cache.clear();
    assert!(!cache.has_item(b"foo").unwrap());
}

#[test]
fn testFailedCreateConnection() {
    failed_create_connection();
}

/// `getenv('REDIS_CLUSTER_HOSTS')`: the hosts of a Redis cluster,
/// separated by spaces; the tests skip without it, as upstream's
/// `setUpBeforeClass()` does.
pub fn cluster_hosts() -> Option<String> {
    let hosts = std::env::var("REDIS_CLUSTER_HOSTS")
        .ok()
        .filter(|h| !h.is_empty());
    if hosts.is_none() {
        eprintln!("REDIS_CLUSTER_HOSTS env var is not defined.");
    }
    hosts
}

/// `AbstractAdapter::createConnection('redis:?host[h1]&host[h2]...',
/// ['lazy' => true, 'redis_cluster' => true])` with `Redis::OPT_PREFIX`
/// set to `prefix_`.
pub fn shared_cluster_with_options() -> RedisConnection {
    let hosts = cluster_hosts().unwrap_or_default();
    let dsn = format!("redis:?host[{}]", hosts.replace(' ', "]&host["));
    let redis = redis_trait::create_connection(
        &dsn,
        &options(&[
            ("lazy", Value::Bool(true)),
            ("redis_cluster", Value::Bool(true)),
        ]),
    )
    .unwrap();
    redis.set_option(php_redis::OPT_PREFIX, &Value::from("prefix_"));
    redis
}

/// `self::$redis` of `setUpBeforeClass()`.
pub fn shared_cluster() -> RedisConnection {
    static REDIS: OnceLock<RedisConnection> = OnceLock::new();
    REDIS.get_or_init(shared_cluster_with_options).clone()
}

/// `provideFailedCreateConnection()`.
const FAILED_CREATE_CONNECTION: &[&str] = &[
    "redis://localhost:1234?redis_cluster=1",
    "redis://foo@localhost?redis_cluster=1",
    "redis://localhost/123?redis_cluster=1",
];

/// `testFailedCreateConnection`, which RedisTagAwareClusterAdapterTest.php
/// inherits.
pub fn failed_create_connection() {
    if cluster_hosts().is_none() {
        return;
    }
    for dsn in FAILED_CREATE_CONNECTION {
        let error = redis_trait::create_connection(dsn, &PhpArray::new()).unwrap_err();
        let exception = Exception::of(&*error).expect("a cache exception");
        assert!(
            exception.instance_of("Symfony\\Component\\Cache\\Exception\\InvalidArgumentException"),
            "{dsn}"
        );
        assert!(
            error.to_string().contains("Redis connection "),
            "{dsn}: {error}"
        );
    }
}
