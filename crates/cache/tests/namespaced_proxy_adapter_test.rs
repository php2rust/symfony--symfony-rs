//! NamespacedProxyAdapterTest.php at symfony/cache: `new ProxyAdapter(new
//! ArrayAdapter($defaultLifetime), 'foo', $defaultLifetime)` (over a
//! `FilesystemAdapter` for `testGetMetadata`), with the tests of
//! ProxyAdapterTest.php and AdapterTestCase.php it inherits. Upstream
//! skips `testPrune`, `testClearWithInvalidPrefix` and the two SQL tests;
//! they are `n/a` in the parity manifest.
//!
//! Upstream: symfony/cache Tests/Adapter/NamespacedProxyAdapterTest.php Tests/Adapter/ProxyAdapterTest.php Tests/Adapter/AdapterTestCase.php

use std::sync::Arc;

use php2rs_rustfony_cache::{ArrayAdapter, FilesystemAdapter, ProxyAdapter};

use crate::{adapter_test_case as cases, proxy_adapter_test as proxy_cases};

/// `createCachePool($defaultLifetime, $testMethod)`.
struct Case;

impl cases::Case for Case {
    type Pool = ProxyAdapter;

    const LABEL: &'static str = "namespaced-proxy";

    fn create(_dir: &[u8], default_lifetime: i64) -> ProxyAdapter {
        let pool = ArrayAdapter::with_options(default_lifetime, true, 0.0, 0, None).unwrap();
        ProxyAdapter::new(Arc::new(pool), b"foo", default_lifetime).unwrap()
    }

    fn create_for(dir: &[u8], default_lifetime: i64, test: &str) -> ProxyAdapter {
        if test == "testGetMetadata" {
            let pool = FilesystemAdapter::create(b"", 0, Some(dir), None).unwrap();
            return ProxyAdapter::new(Arc::new(pool), b"foo", default_lifetime).unwrap();
        }
        Self::create(dir, default_lifetime)
    }
}

#[test]
fn testGet() {
    cases::test_get::<Case>();
}

#[test]
fn testRecursiveGet() {
    cases::test_recursive_get::<Case>();
}

#[test]
fn testDontSaveWhenAskedNotTo() {
    cases::test_dont_save_when_asked_not_to::<Case>();
}

#[test]
fn testGetMetadata() {
    cases::test_get_metadata::<Case>();
}

#[test]
fn testGetReportsFailedSaves() {
    cases::test_get_reports_failed_saves::<Case>();
}

#[test]
fn testExpiration() {
    cases::test_expiration::<Case>();
}

#[test]
fn testNotUnserializable() {
    cases::test_not_unserializable::<Case>();
}

#[test]
fn testClearPrefix() {
    cases::test_clear_prefix::<Case>();
}

#[test]
fn testClearPrefixWithUnderscore() {
    cases::test_clear_prefix_with_underscore::<Case>();
}

#[test]
fn testWeirdDataMatchingMetadataWrappedValues() {
    cases::test_weird_data_matching_metadata_wrapped_values::<Case>();
}

#[test]
fn testNullByteInKey() {
    cases::test_null_byte_in_key::<Case>();
}

#[test]
fn testNumericKeysWorkAfterMemoryLeakPrevention() {
    cases::test_numeric_keys_work_after_memory_leak_prevention::<Case>();
}

#[test]
fn testErrorsDontInvalidate() {
    cases::test_errors_dont_invalidate::<Case>();
}

#[test]
fn testNamespaces() {
    cases::test_namespaces::<Case>();
}

#[test]
fn testDeleteItemsKeepsDeferredItemsWhenAKeyIsInvalid() {
    cases::test_delete_items_keeps_deferred_items_when_a_key_is_invalid::<Case>();
}

#[test]
fn testDefaultLifeTime() {
    cases::test_default_life_time::<Case>();
}

#[test]
#[should_panic(expected = "OK bar")]
fn testProxyfiedItem() {
    crate::proxy_adapter_test::proxyfied_item();
}

#[test]
fn testGetAppliesDefaultLifetime() {
    proxy_cases::get_applies_default_lifetime();
}

#[test]
fn testSavingAnItemInAnotherNamespaceDoesNotOverwriteTheSource() {
    proxy_cases::saving_an_item_in_another_namespace_does_not_overwrite_the_source();
}

#[test]
fn testSubNamespacesOfExternalPoolDoNotShareIdsWithOtherKeys() {
    proxy_cases::sub_namespaces_of_external_pool_do_not_share_ids_with_other_keys();
}

#[test]
fn testKeysOfExternalPoolThatLookLikeSubNamespaces() {
    proxy_cases::keys_of_external_pool_that_look_like_sub_namespaces();
}

#[test]
fn testKeysOfExternalPoolWithoutSubNamespaceKeepTheirIds() {
    proxy_cases::keys_of_external_pool_without_sub_namespace_keep_their_ids();
}
