//! PredisTagAwareReplicationAdapterTest.php at symfony/cache: `new
//! RedisTagAwareAdapter($redis, $namespace, $defaultLifetime)` over the
//! `\Predis\Client` of PredisRedisReplicationAdapterTest.php, with the
//! tests it inherits from AbstractRedisAdapterTestCase.php,
//! AdapterTestCase.php (`adapter_test_case`) and TagAwareTestTrait.php
//! (`tag_aware_test_trait`, whose `testGetMetadata` replaces
//! `AdapterTestCase`'s). The tests skip without
//! `REDIS_REPLICATION_HOSTS`.
//!
//! Upstream: symfony/cache Tests/Adapter/PredisTagAwareReplicationAdapterTest.php Tests/Adapter/PredisRedisReplicationAdapterTest.php Tests/Adapter/AbstractRedisAdapterTestCase.php Tests/Adapter/AdapterTestCase.php Tests/Adapter/TagAwareTestTrait.php Tests/Adapter/RedisTagAwarePruneTestTrait.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_cache::redis_tag_aware_adapter::RedisTagAwareAdapter;
use php2rs_rustfony_cache::redis_trait::PREDIS_CLIENT_CLASS;
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};

use crate::adapter_test_case::{self as cases, Case as _};
use crate::predis_redis_replication_adapter_test::shared_replication;
use crate::predis_replication_adapter_test::replication_hosts;
use crate::redis_adapter_test::{delete_items_when_key_holds_another_type, namespace};
use crate::{redis_tag_aware_prune_test_trait as prune_cases, tag_aware_test_trait as tag_cases};

/// The namespace of upstream's pools.
const CLASS: &str = "Symfony.Component.Cache.Tests.Adapter.PredisTagAwareReplicationAdapterTest";

/// `createCachePool($defaultLifetime, $testMethod)`.
struct Case;

impl cases::Case for Case {
    type Pool = RedisTagAwareAdapter;

    const LABEL: &'static str = "predis-tag-aware-replication";
    const TIME_SENSITIVE: bool = false;

    fn create(dir: &[u8], default_lifetime: i64) -> RedisTagAwareAdapter {
        let redis = shared_replication();
        // assertInstanceOf(\Predis\Client::class, self::$redis)
        assert_eq!(PREDIS_CLIENT_CLASS, redis.class());
        RedisTagAwareAdapter::create(redis, &namespace(CLASS, dir), default_lifetime, None).unwrap()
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
    tag_cases::test_get_metadata::<Case>();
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

#[test]
fn testInvalidTag() {
    if replication_hosts().is_none() {
        return;
    }
    tag_cases::test_invalid_tag::<Case>();
}

#[test]
fn testInvalidateTags() {
    if replication_hosts().is_none() {
        return;
    }
    tag_cases::test_invalidate_tags::<Case>();
}

#[test]
fn testInvalidateCommits() {
    if replication_hosts().is_none() {
        return;
    }
    tag_cases::test_invalidate_commits::<Case>();
}

#[test]
fn testTagsAreCleanedOnSave() {
    if replication_hosts().is_none() {
        return;
    }
    tag_cases::test_tags_are_cleaned_on_save::<Case>();
}

#[test]
fn testTagsAreCleanedOnDelete() {
    if replication_hosts().is_none() {
        return;
    }
    tag_cases::test_tags_are_cleaned_on_delete::<Case>();
}

#[test]
fn testTagsAreKeptOnSaveAfterConcurrentRemoval() {
    if replication_hosts().is_none() {
        return;
    }
    tag_cases::test_tags_are_kept_on_save_after_concurrent_removal::<Case>();
}

#[test]
fn testRefreshAfterExpires() {
    if replication_hosts().is_none() {
        return;
    }
    tag_cases::test_refresh_after_expires::<Case>();
}

#[test]
fn testNamespacesAndTags() {
    if replication_hosts().is_none() {
        return;
    }
    tag_cases::test_namespaces_and_tags::<Case>();
}

#[test]
fn testKeysCannotOverwriteTags() {
    if replication_hosts().is_none() {
        return;
    }
    tag_cases::test_keys_cannot_overwrite_tags::<Case>();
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

#[test]
fn testPruneRemovesDanglingReferencesFromTagSets() {
    if replication_hosts().is_none() {
        return;
    }
    prune_cases::test_prune_removes_dangling_references::<Case>(CLASS, &shared_replication());
}

#[test]
fn testPruneRemovesOrphanedTagSets() {
    if replication_hosts().is_none() {
        return;
    }
    prune_cases::test_prune_removes_orphaned_tag_sets::<Case>(CLASS, &shared_replication());
}

#[test]
fn testPruneRemovesDanglingReferencesToSubNamespacedItems() {
    if replication_hosts().is_none() {
        return;
    }
    prune_cases::test_prune_removes_references_to_sub_namespaced_items::<Case>(
        CLASS,
        &shared_replication(),
    );
}

#[test]
fn testPruneSkipsKeysThatAreNotTagSets() {
    if replication_hosts().is_none() {
        return;
    }
    prune_cases::test_prune_skips_keys_that_are_not_tag_sets::<Case>();
}

#[test]
fn testPruneSkipsKeysThatAreNotTagSetsAfterACommandFailed() {
    if replication_hosts().is_none() {
        return;
    }
    prune_cases::test_prune_skips_keys_after_a_command_failed::<Case>(CLASS, &shared_replication());
}
