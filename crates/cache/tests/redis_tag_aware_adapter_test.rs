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
//! Upstream: symfony/cache Tests/Adapter/RedisTagAwareAdapterTest.php Tests/Adapter/RedisAdapterTest.php Tests/Adapter/AbstractRedisAdapterTestCase.php Tests/Adapter/AdapterTestCase.php Tests/Adapter/TagAwareTestTrait.php Tests/Adapter/RedisTagAwarePruneTestTrait.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_cache::redis_tag_aware_adapter::RedisTagAwareAdapter;
use php2rs_rustfony_cache::redis_trait::{self, RedisConnection};
use php2rs_rustfony_cache::{TagAwareAdapterInterface, php_redis};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use symfony_cache_contracts::ItemInterface;

use crate::redis_adapter_test::{
    self as redis, delete_items_when_key_holds_another_type, namespace, options, redis_available,
    redis_host,
};
use crate::{
    adapter_test_case as cases, redis_tag_aware_prune_test_trait as prune_cases,
    tag_aware_test_trait as tag_cases,
};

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
    delete_items_when_key_holds_another_type::<Case>(CLASS, &redis::shared_redis());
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
fn testGetReportsFailedSaves() {
    if !redis_available() {
        return;
    }
    cases::test_get_reports_failed_saves::<Case>();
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

#[test]
fn testKeysCannotOverwriteTags() {
    if !redis_available() {
        return;
    }
    tag_cases::test_keys_cannot_overwrite_tags::<Case>();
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

/// `StrictKeysRedis`: makes scripts fail when they access a key not
/// passed in KEYS, like servers enforcing it (e.g. Dragonfly).
const PRELUDE: &str = "\
local __redis = redis
local redis = setmetatable({
    call = function(command, key, ...)
        for _, k in ipairs(KEYS) do
            if k == key then
                return __redis.call(command, key, ...)
            end
        end
        error('script tried accessing undeclared key: '..tostring(key))
    end,
}, {__index = __redis})
";

/// Upstream's subclass of `\Redis` adds the prelude in `eval()`; here the
/// pool's two scripts run with it on the tag of an item, as
/// `doInvalidate()` calls them.
#[test]
fn testInvalidateTagsOnlyAccessesDeclaredKeys() {
    if !redis_available() {
        return;
    }
    let redis = redis_trait::create_connection(&format!("redis://{}", redis_host()), &options(&[]))
        .unwrap();
    let pool = RedisTagAwareAdapter::create(redis.clone(), b"strict", 0, None).unwrap();
    pool.clear();
    let mut item = pool.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    item.tag(&Value::from("tag")).unwrap();
    assert!(pool.save(&item));

    let id: &[u8] = b"strict:\x01tags\x01tag";
    let tmp: &[u8] = b"{strict:\x01tags\x01tag}strict:\x01tags\x01tag";
    let eval = |script: &str, args: &[&[u8]]| {
        let script = format!("{PRELUDE}{script}");
        let args = [&[&b"2"[..], id, tmp], args].concat();
        let reply = redis.call("EVAL", script.as_bytes(), &args).unwrap();
        let Value::Array(reply) = reply.unwrap() else {
            panic!("the reply of SSCAN");
        };
        let values: Vec<Value> = reply.values().cloned().collect();
        (values[0].clone(), values[1].clone())
    };
    let zero = Value::from("0");
    let invalidate = include_str!("../src/redis_tag_aware_adapter/invalidate.lua");
    let next = include_str!("../src/redis_tag_aware_adapter/invalidate_next.lua");
    let foo = Value::Array(php2rs_compatibility_tools::value::PhpArray::list([
        Value::from("strict:foo"),
    ]));
    assert_eq!((zero.clone(), foo), eval(invalidate, &[b"", b"1"]));
    let none = Value::Array(php2rs_compatibility_tools::value::PhpArray::new());
    assert_eq!((zero, none), eval(next, &[b"strict:foo", b"0"]));

    pool.save(&item);
    assert!(pool.invalidate_tags(&[b"tag"]).unwrap());
    assert!(!pool.get_item(b"foo").unwrap().is_hit());
}

#[test]
fn testPruneRemovesDanglingReferencesFromTagSets() {
    if !redis_available() {
        return;
    }
    prune_cases::test_prune_removes_dangling_references::<Case>(CLASS, &redis::shared_redis());
}

#[test]
fn testPruneRemovesOrphanedTagSets() {
    if !redis_available() {
        return;
    }
    prune_cases::test_prune_removes_orphaned_tag_sets::<Case>(CLASS, &redis::shared_redis());
}

#[test]
fn testPruneRemovesDanglingReferencesToSubNamespacedItems() {
    if !redis_available() {
        return;
    }
    prune_cases::test_prune_removes_references_to_sub_namespaced_items::<Case>(
        CLASS,
        &redis::shared_redis(),
    );
}

#[test]
fn testPruneSkipsKeysThatAreNotTagSets() {
    if !redis_available() {
        return;
    }
    prune_cases::test_prune_skips_keys_that_are_not_tag_sets::<Case>();
}

#[test]
fn testPruneSkipsKeysThatAreNotTagSetsAfterACommandFailed() {
    if !redis_available() {
        return;
    }
    prune_cases::test_prune_skips_keys_after_a_command_failed::<Case>(
        CLASS,
        &redis::shared_redis(),
    );
}

#[test]
fn testClearWithClientPrefixKeepsUnrelatedKeys() {
    redis::clear_with_client_prefix_keeps_unrelated_keys("RedisTagAwareAdapterTest");
}

#[test]
fn testClearReportsFailedDeletion() {
    redis::clear_reports_failed_deletion("no-delete-tag-aware");
}
