//! PredisReplicationAdapterTest.php at symfony/cache: `new
//! RedisAdapter($redis, $namespace, $defaultLifetime)` over `new
//! \Predis\Client($hosts, ['replication' => 'predis', 'prefix' =>
//! 'prefix_'])` with the hosts of `REDIS_REPLICATION_HOSTS` (the last one
//! the master), with the tests of AbstractRedisAdapterTestCase.php and
//! AdapterTestCase.php (`adapter_test_case`). The tests skip without a
//! Redis server at `REDIS_HOST` or without `REDIS_REPLICATION_HOSTS`.
//!
//! Upstream: symfony/cache Tests/Adapter/PredisReplicationAdapterTest.php Tests/Adapter/AbstractRedisAdapterTestCase.php Tests/Adapter/AdapterTestCase.php

use std::sync::OnceLock;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::redis_adapter::RedisAdapter;
use php2rs_rustfony_cache::redis_tag_aware_adapter::RedisTagAwareAdapter;
use php2rs_rustfony_cache::redis_trait::{PREDIS_CLIENT_CLASS, RedisConnection};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};

use crate::adapter_test_case::{self as cases, Case as _};
use crate::redis_adapter_test::{
    delete_items_when_key_holds_another_type, namespace, options, redis_available,
};

/// The namespace of upstream's pools.
const CLASS: &str = "Symfony.Component.Cache.Tests.Adapter.PredisReplicationAdapterTest";

/// `createCachePool($defaultLifetime, $testMethod)`.
struct Case;

impl cases::Case for Case {
    type Pool = RedisAdapter;

    const LABEL: &'static str = "predis-replication";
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
    if skip() {
        return;
    }
    cases::test_get::<Case>();
}

#[test]
fn testRecursiveGet() {
    if skip() {
        return;
    }
    cases::test_recursive_get::<Case>();
}

#[test]
fn testDontSaveWhenAskedNotTo() {
    if skip() {
        return;
    }
    cases::test_dont_save_when_asked_not_to::<Case>();
}

#[test]
fn testGetMetadata() {
    if skip() {
        return;
    }
    cases::test_get_metadata::<Case>();
}

#[test]
fn testGetReportsFailedSaves() {
    if skip() {
        return;
    }
    cases::test_get_reports_failed_saves::<Case>();
}

#[test]
fn testNotUnserializable() {
    if skip() {
        return;
    }
    cases::test_not_unserializable::<Case>();
}

#[test]
fn testClearPrefix() {
    if skip() {
        return;
    }
    cases::test_clear_prefix::<Case>();
}

#[test]
fn testClearPrefixWithUnderscore() {
    if skip() {
        return;
    }
    cases::test_clear_prefix_with_underscore::<Case>();
}

#[test]
fn testClearWithInvalidPrefix() {
    if skip() {
        return;
    }
    cases::test_clear_with_invalid_prefix::<Case>();
}

#[test]
fn testWeirdDataMatchingMetadataWrappedValues() {
    if skip() {
        return;
    }
    cases::test_weird_data_matching_metadata_wrapped_values::<Case>();
}

#[test]
fn testInvalidKeyWithoutAssertions() {
    if skip() {
        return;
    }
    cases::test_invalid_key_without_assertions::<Case>();
}

#[test]
fn testDeleteItemsWhenKeyHoldsAnotherType() {
    if skip() {
        return;
    }
    delete_items_when_key_holds_another_type::<Case>(CLASS, &shared_client());
}

#[test]
fn testNullByteInKey() {
    if skip() {
        return;
    }
    cases::test_null_byte_in_key::<Case>();
}

#[test]
fn testNumericKeysWorkAfterMemoryLeakPrevention() {
    if skip() {
        return;
    }
    cases::test_numeric_keys_work_after_memory_leak_prevention::<Case>();
}

#[test]
fn testErrorsDontInvalidate() {
    if skip() {
        return;
    }
    cases::test_errors_dont_invalidate::<Case>();
}

#[test]
fn testNamespaces() {
    if skip() {
        return;
    }
    cases::test_namespaces::<Case>();
}

#[test]
fn testDeleteItemsKeepsDeferredItemsWhenAKeyIsInvalid() {
    if skip() {
        return;
    }
    cases::test_delete_items_keeps_deferred_items_when_a_key_is_invalid::<Case>();
}

/// `testClearWithPrefix()` of AbstractRedisAdapterTestCase.php.
#[test]
fn testClearWithPrefix() {
    if skip() {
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

/// `getenv('REDIS_REPLICATION_HOSTS')`: the hosts of a master and its
/// replicas, separated by spaces, the master last; the tests skip
/// without it, as upstream's `setUpBeforeClass()` does.
pub fn replication_hosts() -> Option<String> {
    let hosts = std::env::var("REDIS_REPLICATION_HOSTS")
        .ok()
        .filter(|h| !h.is_empty());
    if hosts.is_none() {
        eprintln!("REDIS_REPLICATION_HOSTS env var is not defined.");
    }
    hosts
}

/// `parent::setUpBeforeClass()` needs a server at `REDIS_HOST`.
fn skip() -> bool {
    !redis_available() || replication_hosts().is_none()
}

/// `self::$redis` of `setUpBeforeClass()`.
fn shared_client() -> RedisConnection {
    static REDIS: OnceLock<RedisConnection> = OnceLock::new();
    REDIS
        .get_or_init(|| {
            let hosts = replication_hosts().unwrap_or_default();
            let hosts: Vec<&str> = hosts.split(' ').collect();
            let mut table = PhpArray::new();
            for (i, host) in hosts.iter().enumerate() {
                let (address, port) = host.split_once(':').unwrap_or((host, ""));
                let mut information = PhpArray::new();
                information.insert("host", Value::from(address));
                information.insert("port", Value::from(port));
                if i == hosts.len() - 1 {
                    information.insert("role", Value::from("master"));
                }
                table.push(Value::Array(information)).unwrap();
            }
            let client = predis::Client::new(
                &Value::Array(table),
                &Value::Array(options(&[
                    ("replication", Value::from("predis")),
                    ("prefix", Value::from("prefix_")),
                ])),
            )
            .unwrap();
            RedisConnection::Predis(client)
        })
        .clone()
}

#[test]
fn testDeleteItemsOnReadOnlyReplica() {
    if skip() {
        return;
    }
    let hosts = replication_hosts().unwrap_or_default();
    let (host, port) = hosts.split(' ').next().unwrap().split_once(':').unwrap();
    let parameters = options(&[("host", Value::from(host)), ("port", Value::from(port))]);
    let replica = predis::Client::new(&Value::Array(parameters), &Value::Null).unwrap();
    let replica = RedisConnection::Predis(replica);

    let keys: &[&[u8]] = &[b"foo", b"bar"];
    let pool = RedisAdapter::create(replica.clone(), b"", 0, None).unwrap();
    assert!(!pool.delete_items(keys).unwrap());
    let pool = RedisTagAwareAdapter::create(replica, b"", 0, None).unwrap();
    assert!(!pool.delete_items(keys).unwrap());
}
