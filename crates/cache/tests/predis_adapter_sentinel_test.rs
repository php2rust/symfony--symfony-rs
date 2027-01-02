//! PredisAdapterSentinelTest.php at symfony/cache: `new
//! RedisAdapter($redis, $namespace, $defaultLifetime)` over the
//! `\Predis\Client` of `createConnection()` with the Sentinels of
//! `REDIS_SENTINEL_HOSTS` and `['redis_sentinel' =>
//! getenv('REDIS_SENTINEL_SERVICE'), 'class' => \Predis\Client::class]`,
//! with the tests of AbstractRedisAdapterTestCase.php and
//! AdapterTestCase.php (`adapter_test_case`). The tests skip without
//! those variables.
//!
//! Upstream: symfony/cache Tests/Adapter/PredisAdapterSentinelTest.php Tests/Adapter/AbstractRedisAdapterTestCase.php Tests/Adapter/AdapterTestCase.php

use std::sync::OnceLock;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_cache::redis_adapter::RedisAdapter;
use php2rs_rustfony_cache::redis_trait::{self, PREDIS_CLIENT_CLASS, RedisConnection};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};

use crate::adapter_test_case::{self as cases, Case as _};
use crate::redis_adapter_sentinel_test::sentinel;
use crate::redis_adapter_test::{delete_items_when_key_holds_another_type, namespace, options};

/// The namespace of upstream's pools.
const CLASS: &str = "Symfony.Component.Cache.Tests.Adapter.PredisAdapterSentinelTest";

/// `createCachePool($defaultLifetime, $testMethod)`.
struct Case;

impl cases::Case for Case {
    type Pool = RedisAdapter;

    const LABEL: &'static str = "predis-sentinel";
    const TIME_SENSITIVE: bool = false;

    fn create(dir: &[u8], default_lifetime: i64) -> RedisAdapter {
        let redis = shared_client();
        // assertInstanceOf(\Predis\Client::class, self::$redis)
        assert_eq!(PREDIS_CLIENT_CLASS, redis.class());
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
    delete_items_when_key_holds_another_type::<Case>(CLASS, &shared_client());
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

/// `testClearWithPrefix()` of AbstractRedisAdapterTestCase.php.
#[test]
fn testClearWithPrefix() {
    if sentinel().is_none() {
        return;
    }
    let cache = Case::create(b"testClearWithPrefix", 0);

    let mut item = cache.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    cache.save(&item);
    assert!(cache.has_item(b"foo").unwrap());

    cache.clear();
    assert!(!cache.has_item(b"foo").unwrap());
}

/// `self::$redis` of `setUpBeforeClass()`.
fn shared_client() -> RedisConnection {
    static REDIS: OnceLock<RedisConnection> = OnceLock::new();
    REDIS
        .get_or_init(|| {
            let (hosts, service) = sentinel().unwrap_or_default();
            let dsn = format!("redis:?host[{}]", hosts.replace(' ', "]&host["));
            redis_trait::create_connection(
                &dsn,
                &options(&[
                    ("redis_sentinel", Value::from(service)),
                    ("class", Value::from(PREDIS_CLIENT_CLASS)),
                ]),
            )
            .unwrap()
        })
        .clone()
}
