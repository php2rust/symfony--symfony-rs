//! RedisTagAwareClusterAdapterTest.php at symfony/cache: `new
//! RedisTagAwareAdapter($redis, ...)` over the `RedisClusterProxy` of
//! `redis_cluster_adapter_test`, with the tests it inherits from
//! RedisClusterAdapterTest.php, AbstractRedisAdapterTestCase.php,
//! AdapterTestCase.php (`adapter_test_case`) and TagAwareTestTrait.php
//! (`tag_aware_test_trait`). The tests skip without `REDIS_CLUSTER_HOSTS`.
//!
//! Upstream: symfony/cache Tests/Adapter/RedisTagAwareClusterAdapterTest.php Tests/Adapter/RedisClusterAdapterTest.php Tests/Adapter/AbstractRedisAdapterTestCase.php Tests/Adapter/AdapterTestCase.php Tests/Adapter/TagAwareTestTrait.php Tests/Adapter/RedisTagAwarePruneTestTrait.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_cache::php_redis_cluster::REDIS_CLUSTER_PROXY_CLASS;
use php2rs_rustfony_cache::redis_tag_aware_adapter::RedisTagAwareAdapter;
use php2rs_rustfony_cache::{TagAwareAdapterInterface, php_redis, redis_trait};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use symfony_cache_contracts::ItemInterface;

use crate::redis_adapter_test::{delete_items_when_key_holds_another_type, namespace, options};
use crate::redis_cluster_adapter_test::{self as redis_cluster, cluster_hosts, shared_cluster};
use crate::{
    adapter_test_case as cases, redis_tag_aware_prune_test_trait as prune_cases,
    tag_aware_test_trait as tag_cases,
};

/// The namespace of upstream's pools.
const CLASS: &str = "Symfony.Component.Cache.Tests.Adapter.RedisTagAwareClusterAdapterTest";

/// `createCachePool($defaultLifetime, $testMethod)`.
struct Case;

impl cases::Case for Case {
    type Pool = RedisTagAwareAdapter;

    const LABEL: &'static str = "redis-tag-aware-cluster";
    const TIME_SENSITIVE: bool = false;

    fn create(dir: &[u8], default_lifetime: i64) -> RedisTagAwareAdapter {
        let redis = shared_cluster();
        // assertInstanceOf(RedisClusterProxy::class, self::$redis)
        assert_eq!(REDIS_CLUSTER_PROXY_CLASS, redis.class());
        RedisTagAwareAdapter::create(redis, &namespace(CLASS, dir), default_lifetime, None).unwrap()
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

#[test]
fn testInvalidTag() {
    if cluster_hosts().is_none() {
        return;
    }
    tag_cases::test_invalid_tag::<Case>();
}

#[test]
fn testInvalidateTags() {
    if cluster_hosts().is_none() {
        return;
    }
    tag_cases::test_invalidate_tags::<Case>();
}

#[test]
fn testInvalidateCommits() {
    if cluster_hosts().is_none() {
        return;
    }
    tag_cases::test_invalidate_commits::<Case>();
}

#[test]
fn testTagsAreCleanedOnSave() {
    if cluster_hosts().is_none() {
        return;
    }
    tag_cases::test_tags_are_cleaned_on_save::<Case>();
}

#[test]
fn testTagsAreCleanedOnDelete() {
    if cluster_hosts().is_none() {
        return;
    }
    tag_cases::test_tags_are_cleaned_on_delete::<Case>();
}

#[test]
fn testTagsAreKeptOnSaveAfterConcurrentRemoval() {
    if cluster_hosts().is_none() {
        return;
    }
    tag_cases::test_tags_are_kept_on_save_after_concurrent_removal::<Case>();
}

#[test]
fn testGetMetadata() {
    if cluster_hosts().is_none() {
        return;
    }
    tag_cases::test_get_metadata::<Case>();
}

#[test]
fn testGetReportsFailedSaves() {
    if cluster_hosts().is_none() {
        return;
    }
    cases::test_get_reports_failed_saves::<Case>();
}

#[test]
fn testRefreshAfterExpires() {
    if cluster_hosts().is_none() {
        return;
    }
    tag_cases::test_refresh_after_expires::<Case>();
}

#[test]
fn testNamespacesAndTags() {
    if cluster_hosts().is_none() {
        return;
    }
    tag_cases::test_namespaces_and_tags::<Case>();
}

#[test]
fn testKeysCannotOverwriteTags() {
    if cluster_hosts().is_none() {
        return;
    }
    tag_cases::test_keys_cannot_overwrite_tags::<Case>();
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
    let redis = redis_cluster::shared_cluster_with_options();
    redis.set_option(php_redis::OPT_SCAN, &Value::Int(php_redis::SCAN_PREFIX));
    let cache =
        RedisTagAwareAdapter::create(redis, &namespace(CLASS, b"testClearWithPrefix"), 0, None)
            .unwrap();

    let mut item = cache.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    cache.save(&item);
    assert!(cache.has_item(b"foo").unwrap());

    cache.clear();
    assert!(!cache.has_item(b"foo").unwrap());
}

#[test]
fn testFailedCreateConnection() {
    redis_cluster::failed_create_connection();
}

#[test]
fn testInvalidateTagsWithHashTagInPrefix() {
    let Some(hosts) = cluster_hosts() else {
        return;
    };
    let dsn = format!("redis:?host[{}]", hosts.replace(' ', "]&host["));
    let redis =
        redis_trait::create_connection(&dsn, &options(&[("redis_cluster", Value::Bool(true))]))
            .unwrap();
    redis.set_option(php_redis::OPT_PREFIX, &Value::from("{app}:"));
    let pool = RedisTagAwareAdapter::create(redis, CLASS.as_bytes(), 0, None).unwrap();

    let mut item = pool.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    item.tag(&Value::from("tag")).unwrap();
    assert!(pool.save(&item));

    assert!(pool.invalidate_tags(&[b"tag"]).unwrap());
    assert!(!pool.get_item(b"foo").unwrap().is_hit());
}

#[test]
fn testPruneRemovesDanglingReferencesFromTagSets() {
    if cluster_hosts().is_none() {
        return;
    }
    prune_cases::test_prune_removes_dangling_references::<Case>(CLASS, &shared_cluster());
}

#[test]
fn testPruneRemovesOrphanedTagSets() {
    if cluster_hosts().is_none() {
        return;
    }
    prune_cases::test_prune_removes_orphaned_tag_sets::<Case>(CLASS, &shared_cluster());
}

#[test]
fn testPruneRemovesDanglingReferencesToSubNamespacedItems() {
    if cluster_hosts().is_none() {
        return;
    }
    prune_cases::test_prune_removes_references_to_sub_namespaced_items::<Case>(
        CLASS,
        &shared_cluster(),
    );
}

#[test]
fn testPruneSkipsKeysThatAreNotTagSets() {
    if cluster_hosts().is_none() {
        return;
    }
    prune_cases::test_prune_skips_keys_that_are_not_tag_sets::<Case>();
}

#[test]
fn testPruneSkipsKeysThatAreNotTagSetsAfterACommandFailed() {
    if cluster_hosts().is_none() {
        return;
    }
    prune_cases::test_prune_skips_keys_after_a_command_failed::<Case>(CLASS, &shared_cluster());
}
