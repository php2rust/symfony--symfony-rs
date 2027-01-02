//! CouchbaseCollectionAdapterTest.php at symfony/cache: `new
//! CouchbaseCollectionAdapter($client, $namespace, $defaultLifetime)` over
//! `createConnection('couchbase://'.COUCHBASE_HOST.'/cache', ['username'
//! => COUCHBASE_USER, 'password' => COUCHBASE_PASS])`, with the
//! AdapterTestCase.php tests it inherits (`adapter_test_case`) and its own
//! `testExpiration`.
//!
//! `COUCHBASE_HOST`, `COUCHBASE_USER` and `COUCHBASE_PASS` default to
//! upstream's phpunit.xml.dist values (`localhost`, `Administrator`,
//! `111111@`); without a server there, or without its `cache` bucket, the
//! tests skip with a note on stderr. Each test has a namespace of its own
//! (Rust runs the tests in parallel on one bucket).
//!
//! Upstream: symfony/cache Tests/Adapter/CouchbaseCollectionAdapterTest.php Tests/Adapter/AdapterTestCase.php

use std::sync::OnceLock;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::couchbase_collection_adapter::{self, CouchbaseCollectionAdapter};
use php2rs_rustfony_cache::php_couchbase::Collection;
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Ttl};

use crate::adapter_test_case as cases;
use crate::redis_adapter_test::namespace;

/// `str_replace('\\', '.', __CLASS__)`.
const CLASS: &str = "Symfony.Component.Cache.Tests.Adapter.CouchbaseCollectionAdapterTest";

fn env(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_owned())
}

/// `getenv('COUCHBASE_HOST')`.
pub fn couchbase_host() -> String {
    env("COUCHBASE_HOST", "localhost")
}

/// `['username' => getenv('COUCHBASE_USER'), 'password' => getenv('COUCHBASE_PASS')]`.
pub fn credentials() -> PhpArray {
    let mut options = PhpArray::new();
    options.insert(
        "username",
        Value::from(env("COUCHBASE_USER", "Administrator")),
    );
    options.insert("password", Value::from(env("COUCHBASE_PASS", "111111@")));
    options
}

/// A collection of the `cache` bucket: `None` (with a note) without a
/// server.
pub fn connect() -> Option<Collection> {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    let collection = couchbase_collection_adapter::create_connection(
        &Value::from(format!("couchbase://{}/cache", couchbase_host())),
        &credentials(),
    );
    let available = *AVAILABLE.get_or_init(|| match &collection {
        Ok(_) => true,
        Err(e) => {
            eprintln!("Couchbase error: {e}; the Couchbase tests are skipped");
            false
        }
    });
    if available { collection.ok() } else { None }
}

fn available() -> bool {
    connect().is_some()
}

/// `createCachePool($defaultLifetime)`.
struct Case;

impl cases::Case for Case {
    type Pool = CouchbaseCollectionAdapter;

    const LABEL: &'static str = "couchbase";
    const TIME_SENSITIVE: bool = false;

    fn create(dir: &[u8], default_lifetime: i64) -> CouchbaseCollectionAdapter {
        let client = connect().unwrap();
        CouchbaseCollectionAdapter::create(client, &namespace(CLASS, dir), default_lifetime, None)
            .unwrap()
    }
}

#[test]
fn testGet() {
    if available() {
        cases::test_get::<Case>();
    }
}

#[test]
fn testRecursiveGet() {
    if available() {
        cases::test_recursive_get::<Case>();
    }
}

#[test]
fn testDontSaveWhenAskedNotTo() {
    if available() {
        cases::test_dont_save_when_asked_not_to::<Case>();
    }
}

#[test]
fn testGetMetadata() {
    if available() {
        cases::test_get_metadata::<Case>();
    }
}

#[test]
fn testGetReportsFailedSaves() {
    if available() {
        cases::test_get_reports_failed_saves::<Case>();
    }
}

/// Upstream's own `testExpiration`: Couchbase takes an expiry above 30
/// days as a Unix time, so `k2` lives a day.
#[test]
fn testExpiration() {
    if !available() {
        return;
    }
    let cache = cases::create_cache_pool::<Case>("testExpiration");
    let mut item = cache.get_item(b"k1").unwrap();
    item.set(Value::from("v1"))
        .expires_after(Some(Ttl::Seconds(2)));
    cache.save(&item);
    let mut item = cache.get_item(b"k2").unwrap();
    item.set(Value::from("v2"))
        .expires_after(Some(Ttl::Seconds(86400)));
    cache.save(&item);

    cases::pause::<Case>(3);
    let item = cache.get_item(b"k1").unwrap();
    assert!(!item.is_hit());
    assert!(
        item.get().is_null(),
        "Item's value must be null when isHit() is false."
    );

    let item = cache.get_item(b"k2").unwrap();
    assert!(item.is_hit());
    assert_eq!(item.get(), Value::from("v2"));
}

#[test]
fn testNotUnserializable() {
    if available() {
        cases::test_not_unserializable::<Case>();
    }
}

#[test]
fn testWeirdDataMatchingMetadataWrappedValues() {
    if available() {
        cases::test_weird_data_matching_metadata_wrapped_values::<Case>();
    }
}

#[test]
fn testInvalidKeyWithoutAssertions() {
    if available() {
        cases::test_invalid_key_without_assertions::<Case>();
    }
}

#[test]
fn testNullByteInKey() {
    if available() {
        cases::test_null_byte_in_key::<Case>();
    }
}

#[test]
fn testNumericKeysWorkAfterMemoryLeakPrevention() {
    if available() {
        cases::test_numeric_keys_work_after_memory_leak_prevention::<Case>();
    }
}

#[test]
fn testErrorsDontInvalidate() {
    if available() {
        cases::test_errors_dont_invalidate::<Case>();
    }
}

#[test]
fn testNamespaces() {
    if available() {
        cases::test_namespaces::<Case>();
    }
}

#[test]
fn testDeleteItemsKeepsDeferredItemsWhenAKeyIsInvalid() {
    if available() {
        cases::test_delete_items_keeps_deferred_items_when_a_key_is_invalid::<Case>();
    }
}

#[test]
fn testDefaultLifeTime() {
    if available() {
        cases::test_default_life_time::<Case>();
    }
}
