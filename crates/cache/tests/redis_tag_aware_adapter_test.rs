//! RedisTagAwareAdapterTest.php at symfony/cache: `new
//! RedisTagAwareAdapter($redis, $namespace, $defaultLifetime)` over the
//! `RedisProxy` of `redis_adapter_test`, with the tests it inherits from
//! RedisAdapterTest.php, AbstractRedisAdapterTestCase.php and
//! AdapterTestCase.php (`adapter_test_case`) and TagAwareTestTrait.php's
//! (`tag_aware_test_trait`, whose `testGetMetadata` replaces
//! `AdapterTestCase`'s). The tests skip without a Redis server. The
//! `createConnection()` tests are RedisAdapterTest.php's, which upstream
//! runs again in this class.
//!
//! Upstream: symfony/cache Tests/Adapter/RedisTagAwareAdapterTest.php Tests/Adapter/RedisAdapterTest.php Tests/Adapter/AbstractRedisAdapterTestCase.php Tests/Adapter/AdapterTestCase.php Tests/Adapter/TagAwareTestTrait.php

use php_value::Value;
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use symfony_cache::php_redis;
use symfony_cache::redis_tag_aware_adapter::RedisTagAwareAdapter;
use symfony_cache::redis_trait::{self, RedisConnection};
use symfony_cache_contracts::ItemInterface;

use crate::redis_adapter_test::{self as redis, namespace, options, redis_available, redis_host};
use crate::{adapter_test_case as cases, tag_aware_test_trait as tag_cases};

/// The namespace of upstream's pools.
const CLASS: &str = "Symfony.Component.Cache.Tests.Adapter.RedisTagAwareAdapterTest";

/// `createCachePool($defaultLifetime, $testMethod)`.
struct Case;

impl cases::Case for Case {
    type Pool = RedisTagAwareAdapter;

    const LABEL: &'static str = "redis-tag-aware";
    const TIME_SENSITIVE: bool = false;

    fn create(dir: &[u8], default_lifetime: i64) -> RedisTagAwareAdapter {
        let redis = redis::shared_redis();
        // assertInstanceOf(RedisProxy::class, self::$redis)
        assert_eq!(php_redis::REDIS_PROXY_CLASS, redis.class());
        RedisTagAwareAdapter::create(redis, &namespace(CLASS, dir), default_lifetime, None).unwrap()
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
fn testInvalidTag() {
    if !redis_available() {
        return;
    }
    tag_cases::test_invalid_tag::<Case>();
}

#[test]
fn testInvalidateTags() {
    if !redis_available() {
        return;
    }
    tag_cases::test_invalidate_tags::<Case>();
}

#[test]
fn testInvalidateCommits() {
    if !redis_available() {
        return;
    }
    tag_cases::test_invalidate_commits::<Case>();
}

#[test]
fn testTagsAreCleanedOnSave() {
    if !redis_available() {
        return;
    }
    tag_cases::test_tags_are_cleaned_on_save::<Case>();
}

#[test]
fn testTagsAreCleanedOnDelete() {
    if !redis_available() {
        return;
    }
    tag_cases::test_tags_are_cleaned_on_delete::<Case>();
}

#[test]
fn testTagsAreKeptOnSaveAfterConcurrentRemoval() {
    if !redis_available() {
        return;
    }
    tag_cases::test_tags_are_kept_on_save_after_concurrent_removal::<Case>();
}

#[test]
fn testGetMetadata() {
    if !redis_available() {
        return;
    }
    tag_cases::test_get_metadata::<Case>();
}

#[test]
fn testRefreshAfterExpires() {
    if !redis_available() {
        return;
    }
    tag_cases::test_refresh_after_expires::<Case>();
}

#[test]
fn testNamespacesAndTags() {
    if !redis_available() {
        return;
    }
    tag_cases::test_namespaces_and_tags::<Case>();
}

/// `AbstractRedisAdapterTestCase::testClearWithPrefix`: the pool of this
/// test has `Redis::SCAN_PREFIX` set on its connection (its own here, as
/// the other tests run at the same time).
#[test]
fn testClearWithPrefix() {
    if !redis_available() {
        return;
    }
    let redis = redis_trait::create_connection(
        &format!("redis://{}", redis_host()),
        &options(&[("lazy", Value::Bool(true))]),
    )
    .unwrap();
    redis.set_option(php_redis::OPT_SCAN, &Value::Int(php_redis::SCAN_PREFIX));
    let cache = RedisTagAwareAdapter::create(
        redis,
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

#[test]
fn testCreateHostConnection() {
    redis::create_host_connection();
}

#[test]
fn testCreateSocketConnection() {
    redis::create_socket_connection();
}

#[test]
fn testCreateTlsConnection() {
    redis::create_tls_connection();
}

#[test]
fn testFailedCreateConnection() {
    redis::failed_create_connection();
}

#[test]
fn testInvalidCreateConnection() {
    redis::invalid_create_connection();
}

#[test]
fn testAclUserPasswordAuth() {
    redis::acl_user_password_auth();
}

#[test]
fn testClearWithGlobCharactersInConnectionPrefix() {
    redis::clear_with_glob_characters_in_connection_prefix();
}

/// A pool on a connection of its own.
fn own_pool(name: &str) -> RedisTagAwareAdapter {
    let redis: RedisConnection =
        redis_trait::create_connection(&format!("redis://{}", redis_host()), &options(&[]))
            .unwrap();
    RedisTagAwareAdapter::create(redis, format!("{CLASS}.{name}").as_bytes(), 0, None).unwrap()
}

/// The script of `doDeleteYieldTags()` reads the tags from the compact
/// format, so deleting a tagged item removes it from its tag's set.
#[test]
fn deleting_a_tagged_item_removes_it_from_the_tag() {
    if !redis_available() {
        return;
    }
    let pool = own_pool("deleting_a_tagged_item");
    pool.clear();
    let mut item = pool.get_item(b"k").unwrap();
    item.set(Value::from("v"));
    item.tag(&Value::from("t")).unwrap();
    pool.save(&item);
    let redis = pool.backend().connection().as_redis().unwrap().clone();
    let set = |name: &str| {
        let mut key = format!("{CLASS}.deleting_a_tagged_item:").into_bytes();
        key.extend_from_slice(b"\x01tags\x01");
        key.extend_from_slice(name.as_bytes());
        redis
            .command(&php_redis::Command::raw("SCARD", [key]))
            .unwrap()
    };
    assert_eq!(Value::Int(1), set("t"));
    assert!(pool.delete_item(b"k").unwrap());
    assert_eq!(Value::Int(0), set("t"));
}
