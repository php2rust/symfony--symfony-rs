//! RedisAdapterSentinelTest.php at symfony/cache: `new RedisAdapter($redis,
//! $namespace, $defaultLifetime)` over the `\Redis` of `createConnection()`
//! with the Sentinels of `REDIS_SENTINEL_HOSTS` and the service of
//! `REDIS_SENTINEL_SERVICE`, with the tests of
//! AbstractRedisAdapterTestCase.php and AdapterTestCase.php
//! (`adapter_test_case`). The tests skip without those variables.
//!
//! Upstream: symfony/cache Tests/Adapter/RedisAdapterSentinelTest.php Tests/Adapter/AbstractRedisAdapterTestCase.php Tests/Adapter/AdapterTestCase.php

use std::sync::OnceLock;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::exception::Exception;
use php2rs_rustfony_cache::php_redis;
use php2rs_rustfony_cache::redis_adapter::RedisAdapter;
use php2rs_rustfony_cache::redis_trait::{self, RedisConnection};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};

use crate::adapter_test_case as cases;
use crate::redis_adapter_test::{delete_items_when_key_holds_another_type, namespace, options};

/// The namespace of upstream's pools.
const CLASS: &str = "Symfony.Component.Cache.Tests.Adapter.RedisAdapterSentinelTest";

/// `createCachePool($defaultLifetime, $testMethod)`.
struct Case;

impl cases::Case for Case {
    type Pool = RedisAdapter;

    const LABEL: &'static str = "redis-sentinel";
    const TIME_SENSITIVE: bool = false;

    fn create(dir: &[u8], default_lifetime: i64) -> RedisAdapter {
        let redis = shared_sentinel();
        RedisAdapter::create(redis, &namespace(CLASS, dir), default_lifetime, None).unwrap()
    }
}

#[test]
fn testGet() {
    if sentinel().is_none() {
        return;
    }
    cases::test_get::<Case>();
}

#[test]
fn testRecursiveGet() {
    if sentinel().is_none() {
        return;
    }
    cases::test_recursive_get::<Case>();
}

#[test]
fn testDontSaveWhenAskedNotTo() {
    if sentinel().is_none() {
        return;
    }
    cases::test_dont_save_when_asked_not_to::<Case>();
}

#[test]
fn testGetMetadata() {
    if sentinel().is_none() {
        return;
    }
    cases::test_get_metadata::<Case>();
}

#[test]
fn testGetReportsFailedSaves() {
    if sentinel().is_none() {
        return;
    }
    cases::test_get_reports_failed_saves::<Case>();
}

#[test]
fn testNotUnserializable() {
    if sentinel().is_none() {
        return;
    }
    cases::test_not_unserializable::<Case>();
}

#[test]
fn testClearPrefix() {
    if sentinel().is_none() {
        return;
    }
    cases::test_clear_prefix::<Case>();
}

#[test]
fn testClearPrefixWithUnderscore() {
    if sentinel().is_none() {
        return;
    }
    cases::test_clear_prefix_with_underscore::<Case>();
}

#[test]
fn testClearWithInvalidPrefix() {
    if sentinel().is_none() {
        return;
    }
    cases::test_clear_with_invalid_prefix::<Case>();
}

#[test]
fn testWeirdDataMatchingMetadataWrappedValues() {
    if sentinel().is_none() {
        return;
    }
    cases::test_weird_data_matching_metadata_wrapped_values::<Case>();
}

#[test]
fn testInvalidKeyWithoutAssertions() {
    if sentinel().is_none() {
        return;
    }
    cases::test_invalid_key_without_assertions::<Case>();
}

#[test]
fn testDeleteItemsWhenKeyHoldsAnotherType() {
    if sentinel().is_none() {
        return;
    }
    delete_items_when_key_holds_another_type::<Case>(CLASS, &shared_sentinel());
}

#[test]
fn testNullByteInKey() {
    if sentinel().is_none() {
        return;
    }
    cases::test_null_byte_in_key::<Case>();
}

#[test]
fn testNumericKeysWorkAfterMemoryLeakPrevention() {
    if sentinel().is_none() {
        return;
    }
    cases::test_numeric_keys_work_after_memory_leak_prevention::<Case>();
}

#[test]
fn testErrorsDontInvalidate() {
    if sentinel().is_none() {
        return;
    }
    cases::test_errors_dont_invalidate::<Case>();
}

#[test]
fn testNamespaces() {
    if sentinel().is_none() {
        return;
    }
    cases::test_namespaces::<Case>();
}

#[test]
fn testDeleteItemsKeepsDeferredItemsWhenAKeyIsInvalid() {
    if sentinel().is_none() {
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
    if sentinel().is_none() {
        return;
    }
    let redis = sentinel_connection();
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
fn testInvalidDSNHasBothClusterAndSentinel() {
    if sentinel().is_none() {
        return;
    }
    let dsn = "redis:?host[redis1]&host[redis2]&host[redis3]&cluster=1&sentinel=mymaster";
    let error = redis_trait::create_connection(dsn, &PhpArray::new()).unwrap_err();
    assert_invalid_argument(&*error);
    assert!(
        error
            .to_string()
            .contains("Cannot use both \"cluster\" and \"sentinel\" at the same time."),
        "{error}"
    );
}

#[test]
fn testExceptionMessageWhenFailingToRetrieveMasterInformation() {
    let Some((hosts, _)) = sentinel() else {
        return;
    };
    let dsn = format!("redis:?host[{}]", hosts.replace(' ', "]&host["));
    let error = redis_trait::create_connection(
        &dsn,
        &options(&[("sentinel", Value::from("invalid-masterset-name"))]),
    )
    .unwrap_err();
    assert_invalid_argument(&*error);
    assert!(
        error.to_string().contains(
            "Failed to retrieve master information from sentinel \"invalid-masterset-name\"."
        ),
        "{error}"
    );
}

/// `expectException(InvalidArgumentException::class)`.
fn assert_invalid_argument(error: &(dyn std::error::Error + Send + Sync + 'static)) {
    let exception = Exception::of(error).expect("a cache exception");
    assert!(
        exception.instance_of("Symfony\\Component\\Cache\\Exception\\InvalidArgumentException")
    );
}

/// `getenv('REDIS_SENTINEL_HOSTS')` and `getenv('REDIS_SENTINEL_SERVICE')`;
/// the tests skip without them, as upstream's `setUpBeforeClass()` does.
pub fn sentinel() -> Option<(String, String)> {
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let Some(hosts) = var("REDIS_SENTINEL_HOSTS") else {
        eprintln!("REDIS_SENTINEL_HOSTS env var is not defined.");
        return None;
    };
    let Some(service) = var("REDIS_SENTINEL_SERVICE") else {
        eprintln!("REDIS_SENTINEL_SERVICE env var is not defined.");
        return None;
    };
    Some((hosts, service))
}

/// `AbstractAdapter::createConnection('redis:?host[h1]&host[h2]...&timeout=0
/// &retry_interval=0&read_timeout=0', ['sentinel' => $service, 'prefix' =>
/// 'prefix_'])`.
fn sentinel_connection() -> RedisConnection {
    let (hosts, service) = sentinel().unwrap_or_default();
    let dsn = format!(
        "redis:?host[{}]&timeout=0&retry_interval=0&read_timeout=0",
        hosts.replace(' ', "]&host[")
    );
    redis_trait::create_connection(
        &dsn,
        &options(&[
            ("sentinel", Value::from(service)),
            ("prefix", Value::from("prefix_")),
        ]),
    )
    .unwrap()
}

/// `self::$redis` of `setUpBeforeClass()`.
fn shared_sentinel() -> RedisConnection {
    static REDIS: OnceLock<RedisConnection> = OnceLock::new();
    REDIS.get_or_init(sentinel_connection).clone()
}
