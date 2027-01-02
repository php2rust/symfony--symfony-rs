//! PredisRedisReplicationAdapterTest.php at symfony/cache: `new
//! RedisAdapter($redis, $namespace, $defaultLifetime)` over the
//! `\Predis\Client` of `createConnection('redis:?host[h1]&host[h2][role]=master',
//! ['replication' => 'predis', 'class' => \Predis\Client::class, 'prefix'
//! => 'prefix_'])` with the hosts of `REDIS_REPLICATION_HOSTS`, with the
//! tests of AbstractRedisAdapterTestCase.php and AdapterTestCase.php
//! (`adapter_test_case`). The tests skip without
//! `REDIS_REPLICATION_HOSTS`.
//!
//! Upstream: symfony/cache Tests/Adapter/PredisRedisReplicationAdapterTest.php Tests/Adapter/AbstractRedisAdapterTestCase.php Tests/Adapter/AdapterTestCase.php

use std::sync::OnceLock;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_cache::redis_adapter::RedisAdapter;
use php2rs_rustfony_cache::redis_trait::{self, PREDIS_CLIENT_CLASS, RedisConnection};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};

use crate::adapter_test_case::{self as cases, Case as _};
use crate::predis_replication_adapter_test::replication_hosts;
use crate::redis_adapter_test::{delete_items_when_key_holds_another_type, namespace, options};

/// The namespace of upstream's pools.
const CLASS: &str = "Symfony.Component.Cache.Tests.Adapter.PredisRedisReplicationAdapterTest";

/// `createCachePool($defaultLifetime, $testMethod)`.
struct Case;

impl cases::Case for Case {
    type Pool = RedisAdapter;

    const LABEL: &'static str = "predis-redis-replication";
    const TIME_SENSITIVE: bool = false;

    fn create(dir: &[u8], default_lifetime: i64) -> RedisAdapter {
        let redis = shared_replication();
        // assertInstanceOf(\Predis\Client::class, self::$redis)
        assert_eq!(PREDIS_CLIENT_CLASS, redis.class());
        RedisAdapter::create(redis, &namespace(CLASS, dir), default_lifetime, None).unwrap()
    }
}

#[test]
fn testGet() {
    if replication_hosts().is_none() {
        return;
    }
    cases::test_get::<Case>();
}

#[test]
fn testRecursiveGet() {
    if replication_hosts().is_none() {
        return;
    }
    cases::test_recursive_get::<Case>();
}

#[test]
fn testDontSaveWhenAskedNotTo() {
    if replication_hosts().is_none() {
        return;
    }
    cases::test_dont_save_when_asked_not_to::<Case>();
}

#[test]
fn testGetMetadata() {
    if replication_hosts().is_none() {
        return;
    }
    cases::test_get_metadata::<Case>();
}

#[test]
fn testGetReportsFailedSaves() {
    if replication_hosts().is_none() {
        return;
    }
    cases::test_get_reports_failed_saves::<Case>();
}

#[test]
fn testNotUnserializable() {
    if replication_hosts().is_none() {
        return;
    }
    cases::test_not_unserializable::<Case>();
}

#[test]
fn testClearPrefix() {
    if replication_hosts().is_none() {
        return;
    }
    cases::test_clear_prefix::<Case>();
}

#[test]
fn testClearPrefixWithUnderscore() {
    if replication_hosts().is_none() {
        return;
    }
    cases::test_clear_prefix_with_underscore::<Case>();
}

#[test]
fn testClearWithInvalidPrefix() {
    if replication_hosts().is_none() {
        return;
    }
    cases::test_clear_with_invalid_prefix::<Case>();
}

#[test]
fn testWeirdDataMatchingMetadataWrappedValues() {
    if replication_hosts().is_none() {
        return;
    }
    cases::test_weird_data_matching_metadata_wrapped_values::<Case>();
}

#[test]
fn testInvalidKeyWithoutAssertions() {
    if replication_hosts().is_none() {
        return;
    }
    cases::test_invalid_key_without_assertions::<Case>();
}

#[test]
fn testDeleteItemsWhenKeyHoldsAnotherType() {
    if replication_hosts().is_none() {
        return;
    }
    delete_items_when_key_holds_another_type::<Case>(CLASS, &shared_replication());
}

#[test]
fn testNullByteInKey() {
    if replication_hosts().is_none() {
        return;
    }
    cases::test_null_byte_in_key::<Case>();
}

#[test]
fn testNumericKeysWorkAfterMemoryLeakPrevention() {
    if replication_hosts().is_none() {
        return;
    }
    cases::test_numeric_keys_work_after_memory_leak_prevention::<Case>();
}

#[test]
fn testErrorsDontInvalidate() {
    if replication_hosts().is_none() {
        return;
    }
    cases::test_errors_dont_invalidate::<Case>();
}

#[test]
fn testNamespaces() {
    if replication_hosts().is_none() {
        return;
    }
    cases::test_namespaces::<Case>();
}

#[test]
fn testDeleteItemsKeepsDeferredItemsWhenAKeyIsInvalid() {
    if replication_hosts().is_none() {
        return;
    }
    cases::test_delete_items_keeps_deferred_items_when_a_key_is_invalid::<Case>();
}

/// `testClearWithPrefix()` of AbstractRedisAdapterTestCase.php.
#[test]
fn testClearWithPrefix() {
    if replication_hosts().is_none() {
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

/// `self::$redis` of `setUpBeforeClass()`, which
/// PredisTagAwareReplicationAdapterTest.php inherits.
pub fn shared_replication() -> RedisConnection {
    static REDIS: OnceLock<RedisConnection> = OnceLock::new();
    REDIS
        .get_or_init(|| {
            let hosts = replication_hosts().unwrap_or_default();
            let dsn = format!(
                "redis:?host[{}][role]=master",
                hosts.replace(' ', "]&host[")
            );
            redis_trait::create_connection(
                &dsn,
                &options(&[
                    ("replication", Value::from("predis")),
                    ("class", Value::from(PREDIS_CLIENT_CLASS)),
                    ("prefix", Value::from("prefix_")),
                ]),
            )
            .unwrap()
        })
        .clone()
}
