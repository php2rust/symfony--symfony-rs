//! MongoDbTagAwareAdapterTest.php at symfony/cache, with the tests of
//! MongoDbAdapterTest.php that it inherits (`mongo_db_adapter_test`, which
//! says when they skip), of AdapterTestCase.php (`adapter_test_case`) and of
//! TagAwareTestTrait.php (`tag_aware_test_trait`, whose `testGetMetadata`
//! replaces `AdapterTestCase`'s).
//!
//! Upstream: symfony/cache Tests/Adapter/MongoDbTagAwareAdapterTest.php Tests/Adapter/MongoDbAdapterTest.php Tests/Adapter/AdapterTestCase.php Tests/Adapter/TagAwareTestTrait.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_cache::TagAwareAdapterInterface;
use php2rs_rustfony_cache::cache_item::SharedPsrClock;
use php2rs_rustfony_cache::mongo_db_adapter::{Mongo, Options};
use php2rs_rustfony_cache::mongo_db_tag_aware_adapter::MongoDbTagAwareAdapter;
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable};
use symfony_cache_contracts::ItemInterface;

use crate::mongo_db_adapter_test::{self as mongo_cases, MongoCase};
use crate::{adapter_test_case as cases, tag_aware_test_trait as tag_cases};

/// `MongoDbTagAwareAdapterTest`.
struct Case;

impl cases::Case for Case {
    type Pool = MongoDbTagAwareAdapter;

    const LABEL: &'static str = "mongodb-tag-aware";

    fn create(_: &[u8], default_lifetime: i64) -> MongoDbTagAwareAdapter {
        mongo_cases::create_pool::<Self>(default_lifetime)
    }
}

impl MongoCase for Case {
    const NAMESPACE: &'static str =
        "Symfony.Component.Cache.Tests.Adapter.MongoDbTagAwareAdapterTest";

    fn create_adapter(
        mongo: Mongo,
        namespace: &str,
        default_lifetime: i64,
        options: Options,
        clock: Option<SharedPsrClock>,
    ) -> Result<MongoDbTagAwareAdapter, Throwable> {
        MongoDbTagAwareAdapter::create(
            mongo,
            namespace.as_bytes(),
            default_lifetime,
            options,
            None,
            clock,
        )
    }

    fn setup(adapter: &MongoDbTagAwareAdapter) {
        adapter.setup().unwrap();
    }
}

impl cases::PruneCase for Case {
    fn is_pruned(_: &MongoDbTagAwareAdapter, name: &[u8]) -> bool {
        mongo_cases::is_pruned(name)
    }
}

#[test]
fn testGet() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    cases::test_get::<Case>();
}

#[test]
fn testRecursiveGet() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    cases::test_recursive_get::<Case>();
}

#[test]
fn testDontSaveWhenAskedNotTo() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    cases::test_dont_save_when_asked_not_to::<Case>();
}

#[test]
fn testGetReportsFailedSaves() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    cases::test_get_reports_failed_saves::<Case>();
}

#[test]
fn testExpiration() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    cases::test_expiration::<Case>();
}

#[test]
fn testNotUnserializable() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    cases::test_not_unserializable::<Case>();
}

#[test]
fn testPrune() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    cases::test_prune::<Case>();
}

#[test]
fn testClearPrefix() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    cases::test_clear_prefix::<Case>();
}

#[test]
fn testClearPrefixWithUnderscore() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    cases::test_clear_prefix_with_underscore::<Case>();
}

#[test]
fn testClearWithInvalidPrefix() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    cases::test_clear_with_invalid_prefix::<Case>();
}

#[test]
fn testWeirdDataMatchingMetadataWrappedValues() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    cases::test_weird_data_matching_metadata_wrapped_values::<Case>();
}

#[test]
fn testInvalidKeyWithoutAssertions() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    cases::test_invalid_key_without_assertions::<Case>();
}

#[test]
fn testNullByteInKey() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    cases::test_null_byte_in_key::<Case>();
}

#[test]
fn testNumericKeysWorkAfterMemoryLeakPrevention() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    cases::test_numeric_keys_work_after_memory_leak_prevention::<Case>();
}

#[test]
fn testErrorsDontInvalidate() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    cases::test_errors_dont_invalidate::<Case>();
}

#[test]
fn testNamespaces() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    cases::test_namespaces::<Case>();
}

#[test]
fn testDeleteItemsKeepsDeferredItemsWhenAKeyIsInvalid() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    cases::test_delete_items_keeps_deferred_items_when_a_key_is_invalid::<Case>();
}

#[test]
fn testDefaultLifeTime() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    cases::test_default_life_time::<Case>();
}

#[test]
fn testClearWithSubNamespaceContainingSql() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    cases::test_clear_with_sub_namespace_containing_sql::<Case>();
}

#[test]
fn testClearWithSubNamespaceContainingLikeWildcards() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    cases::test_clear_with_sub_namespace_containing_like_wildcards::<Case>();
}

#[test]
fn testInvalidTag() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    tag_cases::test_invalid_tag::<Case>();
}

#[test]
fn testInvalidateTags() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    tag_cases::test_invalidate_tags::<Case>();
}

#[test]
fn testInvalidateCommits() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    tag_cases::test_invalidate_commits::<Case>();
}

#[test]
fn testTagsAreCleanedOnSave() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    tag_cases::test_tags_are_cleaned_on_save::<Case>();
}

#[test]
fn testTagsAreCleanedOnDelete() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    tag_cases::test_tags_are_cleaned_on_delete::<Case>();
}

#[test]
fn testTagsAreKeptOnSaveAfterConcurrentRemoval() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    tag_cases::test_tags_are_kept_on_save_after_concurrent_removal::<Case>();
}

#[test]
fn testTagItemExpiry() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    tag_cases::test_tag_item_expiry::<Case>();
}

#[test]
fn testGetMetadata() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    tag_cases::test_get_metadata::<Case>();
}

#[test]
fn testRefreshAfterExpires() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    tag_cases::test_refresh_after_expires::<Case>();
}

#[test]
fn testNamespacesAndTags() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    tag_cases::test_namespaces_and_tags::<Case>();
}

#[test]
fn testKeysCannotOverwriteTags() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    tag_cases::test_keys_cannot_overwrite_tags::<Case>();
}

#[test]
fn testCreateConnectionFromDsnAcceptsDatabaseAndCollection() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    mongo_cases::create_connection_from_dsn_accepts_database_and_collection::<Case>();
}

#[test]
fn testExpiryUsesInjectedClock() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    mongo_cases::expiry_uses_injected_clock::<Case>();
}

#[test]
fn testClearOnlyRemovesTheNamespacePrefix() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    mongo_cases::clear_only_removes_the_namespace_prefix::<Case>();
}

#[test]
fn testExpirationIsStoredAsADate() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    mongo_cases::expiration_is_stored_as_a_date::<Case>();
}

#[test]
fn testItemWithoutLifetimeIsStoredWithoutExpiration() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    mongo_cases::item_without_lifetime_is_stored_without_expiration::<Case>();
}

#[test]
fn testNamespaceLongerThanTheMaxIdLengthIsRejected() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    mongo_cases::namespace_longer_than_the_max_id_length_is_rejected::<Case>();
}

#[test]
fn testSetupCreatesTtlIndex() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    mongo_cases::setup_creates_ttl_index::<Case>();
}

/// `$cache->save($cache->getItem($key)->set($value)->tag($tag))`.
fn save_tagged(cache: &MongoDbTagAwareAdapter, key: &[u8], value: &str, tag: &str) {
    let mut item = cache.get_item(key).unwrap();
    item.set(Value::from(value));
    item.tag(&Value::from(tag)).unwrap();
    cache.save(&item);
}

fn is_hit(cache: &MongoDbTagAwareAdapter, key: &[u8]) -> bool {
    cache.get_item(key).unwrap().is_hit()
}

#[test]
fn testInvalidateSeveralTagsAtOnce() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    let cache = mongo_cases::create_pool::<Case>(0);

    for (key, tag) in [("foo", "tag1"), ("bar", "tag2"), ("baz", "tag3")] {
        save_tagged(&cache, key.as_bytes(), key, tag);
    }

    assert!(cache.invalidate_tags(&[b"tag1", b"tag2"]).unwrap());

    assert!(!is_hit(&cache, b"foo"));
    assert!(!is_hit(&cache, b"bar"));
    assert!(is_hit(&cache, b"baz"));
}

#[test]
fn testDeletingATaggedItemSucceeds() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    let cache = mongo_cases::create_pool::<Case>(0);

    save_tagged(&cache, b"foo", "bar", "tag1");

    assert!(cache.delete_item(b"foo").unwrap());
    assert!(!is_hit(&cache, b"foo"));
}

#[test]
fn testUntaggedItemIsStoredWithoutTags() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    let cache = mongo_cases::create_pool::<Case>(0);

    let mut item = cache.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    cache.save(&item);

    // no "tags" at all, not even an empty array, so the partial index does not index the item
    assert_eq!(None, mongo_cases::find_one().get("tags"));
}

#[test]
fn testSavingWithoutLifetimeRemovesTheExpiration() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    let cache = mongo_cases::create_pool::<Case>(0);

    mongo_cases::save(&cache, b"foo", "bar", Some(300));
    mongo_cases::save(&cache, b"foo", "baz", None);

    assert_eq!(None, mongo_cases::find_one().get("expires_at"));
}

#[test]
fn testSetupCreatesTagsIndex() {
    let Some(_guard) = mongo_cases::setup() else {
        return;
    };
    let adapter = mongo_cases::create_pool::<Case>(0);
    Case::setup(&adapter);

    assert_eq!(
        Some(&mongo_cases::exists("tags")),
        mongo_cases::index("tags_1").get("partialFilterExpression")
    );
}
