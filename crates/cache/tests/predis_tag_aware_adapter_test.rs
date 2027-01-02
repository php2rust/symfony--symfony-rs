//! PredisTagAwareAdapterTest.php at symfony/cache: `new
//! RedisTagAwareAdapter($redis, $namespace, $defaultLifetime)` over the
//! `\Predis\Client` of `predis_adapter_test`, with the tests it inherits
//! from PredisAdapterTest.php, AbstractRedisAdapterTestCase.php,
//! AdapterTestCase.php (`adapter_test_case`) and TagAwareTestTrait.php
//! (`tag_aware_test_trait`, whose `testGetMetadata` replaces
//! `AdapterTestCase`'s).
//! The tests skip without a Redis server at `REDIS_HOST`, as
//! upstream's `setUpBeforeClass()` does.
//!
//! Upstream: symfony/cache Tests/Adapter/PredisTagAwareAdapterTest.php Tests/Adapter/PredisAdapterTest.php Tests/Adapter/AbstractRedisAdapterTestCase.php Tests/Adapter/AdapterTestCase.php Tests/Adapter/TagAwareTestTrait.php Tests/Adapter/RedisTagAwarePruneTestTrait.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_cache::redis_tag_aware_adapter::RedisTagAwareAdapter;
use php2rs_rustfony_cache::redis_trait::{PREDIS_CLIENT_CLASS, RedisConnection};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};

use crate::adapter_test_case::{self as cases, Case as _};
use crate::predis_adapter_test::{self as predis_cases, shared_predis};
use crate::redis_adapter_test::{
    delete_items_when_key_holds_another_type, namespace, redis_available,
};
use crate::{redis_tag_aware_prune_test_trait as prune_cases, tag_aware_test_trait as tag_cases};

/// The namespace of upstream's pools.
const CLASS: &str = "Symfony.Component.Cache.Tests.Adapter.PredisTagAwareAdapterTest";

/// `createCachePool($defaultLifetime, $testMethod)`.
struct Case;

impl cases::Case for Case {
    type Pool = RedisTagAwareAdapter;

    const LABEL: &'static str = "predis-tag-aware";
    const TIME_SENSITIVE: bool = false;

    fn create(dir: &[u8], default_lifetime: i64) -> RedisTagAwareAdapter {
        let redis = RedisConnection::Predis(shared_predis());
        // assertInstanceOf(\Predis\Client::class, self::$redis)
        assert_eq!(PREDIS_CLIENT_CLASS, redis.class());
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
    delete_items_when_key_holds_another_type::<Case>(
        CLASS,
        &RedisConnection::Predis(shared_predis()),
    );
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

/// `testClearWithPrefix()` of AbstractRedisAdapterTestCase.php.
#[test]
fn testClearWithPrefix() {
    if !redis_available() {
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
fn testCreateConnection() {
    predis_cases::create_connection();
}

#[test]
fn testCreateConnectionWithAuthFromQueryString() {
    predis_cases::create_connection_with_auth_from_query_string();
}

#[test]
fn testCreateConnectionWithAclAuthFromOptions() {
    predis_cases::create_connection_with_acl_auth_from_options();
}

#[test]
fn testCreateConnectionWithAnInvalidAuthShape() {
    predis_cases::create_connection_with_an_invalid_auth_shape();
}

#[test]
fn testCreateSslConnection() {
    predis_cases::create_ssl_connection();
}

#[test]
fn testAclUserPasswordAuth() {
    predis_cases::acl_user_password_auth();
}

#[test]
fn testClearWithGlobCharactersInConnectionPrefix() {
    predis_cases::clear_with_glob_characters_in_connection_prefix();
}

#[test]
fn testCreateSslSentinelConnection() {
    predis_cases::create_ssl_sentinel_connection();
}

#[test]
fn testCreateSslClusterConnection() {
    predis_cases::create_ssl_cluster_connection();
}

#[test]
fn testPruneRemovesDanglingReferencesFromTagSets() {
    if !redis_available() {
        return;
    }
    prune_cases::test_prune_removes_dangling_references::<Case>(
        CLASS,
        &RedisConnection::Predis(shared_predis()),
    );
}

#[test]
fn testPruneRemovesOrphanedTagSets() {
    if !redis_available() {
        return;
    }
    prune_cases::test_prune_removes_orphaned_tag_sets::<Case>(
        CLASS,
        &RedisConnection::Predis(shared_predis()),
    );
}

#[test]
fn testPruneRemovesDanglingReferencesToSubNamespacedItems() {
    if !redis_available() {
        return;
    }
    prune_cases::test_prune_removes_references_to_sub_namespaced_items::<Case>(
        CLASS,
        &RedisConnection::Predis(shared_predis()),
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
        &RedisConnection::Predis(shared_predis()),
    );
}
