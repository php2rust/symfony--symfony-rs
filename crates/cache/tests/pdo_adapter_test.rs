//! PdoAdapterTest.php at symfony/cache: `new PdoAdapter('sqlite:'.$dbFile,
//! 'ns', $defaultLifetime)` over a database whose table
//! `setUpBeforeClass()` creates, with the AdapterTestCase.php tests it
//! inherits (`adapter_test_case`). `isPruned()` asks the table, as
//! upstream's does. `testDsnWithPostgreSQL` is `n/a` (upstream skips it
//! without a PostgreSQL server; only `sqlite:` DSNs connect here).
//!
//! Upstream: symfony/cache Tests/Adapter/PdoAdapterTest.php Tests/Adapter/AdapterTestCase.php

use php_value::clock::sleep;
use php_value::{Key, Value};
use php2rust_doctrine_dbal::ParameterType;
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Ttl};
use symfony_cache::pdo_adapter::{self, ConnOrDsn, Options, PdoAdapter, PdoConnection};

use crate::adapter_test_case::{self as cases, time_sensitive};

/// `'sqlite:'.self::$dbFile` in the test's directory.
fn dsn(dir: &[u8]) -> String {
    format!("sqlite:{}/sf_sqlite_cache", String::from_utf8_lossy(dir))
}

/// `createCachePool($defaultLifetime)`, the table created once.
struct Case;

impl cases::Case for Case {
    type Pool = PdoAdapter;

    const LABEL: &'static str = "pdo";

    fn create(dir: &[u8], default_lifetime: i64) -> PdoAdapter {
        if let Some(path) = php_value::path::to_path(dir) {
            let _ = std::fs::create_dir_all(path);
        }
        // setUpBeforeClass(): createTable(), which fails once it exists
        let _ = PdoAdapter::create(ConnOrDsn::Dsn(dsn(dir)), b"", 0, Options::default(), None)
            .unwrap()
            .create_table();
        PdoAdapter::create(
            ConnOrDsn::Dsn(dsn(dir)),
            b"ns",
            default_lifetime,
            Options::default(),
            None,
        )
        .unwrap()
    }
}

impl cases::PruneCase for Case {
    /// `isPruned($cache, $name)`: no row whose id ends with the name.
    fn is_pruned(cache: &PdoAdapter, name: &[u8]) -> bool {
        let mut pattern = b"%".to_vec();
        pattern.extend_from_slice(name);
        let rows = cache
            .backend()
            .get_connection()
            .unwrap()
            .execute(
                "SELECT 1 FROM cache_items WHERE item_id LIKE :id",
                &[(
                    Key::from(":id"),
                    Value::String(pattern.into()),
                    ParameterType::String,
                )],
            )
            .unwrap();
        rows.first().and_then(|row| row.first()) != Some(&Value::Int(1))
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
fn testExpiration() {
    cases::test_expiration::<Case>();
}

#[test]
fn testNotUnserializable() {
    cases::test_not_unserializable::<Case>();
}

#[test]
fn testPrune() {
    cases::test_prune::<Case>();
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
fn testClearWithInvalidPrefix() {
    cases::test_clear_with_invalid_prefix::<Case>();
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
fn testDefaultLifeTime() {
    cases::test_default_life_time::<Case>();
}

#[test]
fn testClearWithSubNamespaceContainingSql() {
    cases::test_clear_with_sub_namespace_containing_sql::<Case>();
}

#[test]
fn testClearWithSubNamespaceContainingLikeWildcards() {
    cases::test_clear_with_sub_namespace_containing_like_wildcards::<Case>();
}

#[test]
fn testCreateConnectionReturnsStringWithLazyTrue() {
    let dsn = dsn(b"/tmp");
    assert!(matches!(
        pdo_adapter::create_connection(&dsn, true).unwrap(),
        ConnOrDsn::Dsn(d) if d == dsn
    ));
}

#[test]
fn testCreateConnectionReturnsPDOWithLazyFalse() {
    let pool = cases::create_cache_pool::<Case>("testCreateConnectionReturnsPDOWithLazyFalse");
    assert!(matches!(
        pdo_adapter::create_connection(&dsn(&pool.dir()), false).unwrap(),
        ConnOrDsn::Pdo(_)
    ));
}

#[test]
fn testCleanupExpiredItems() {
    let _clock = time_sensitive();
    let pool = cases::create_cache_pool::<Case>("testCleanupExpiredItems");
    let pdo = PdoConnection::new(&dsn(&pool.dir())).unwrap();

    let get_cache_item_count = || {
        let rows = pdo
            .execute("SELECT COUNT(*) FROM cache_items", &[])
            .unwrap();
        php_value::ops::to_int(&rows[0][0])
    };

    assert_eq!(0, get_cache_item_count());

    let cache = &pool.cache;

    let mut item = cache.get_item(b"some_nice_key").unwrap();
    item.expires_after(Some(Ttl::Seconds(1)));
    item.set(Value::Int(1));

    cache.save(&item);
    assert_eq!(1, get_cache_item_count());

    sleep(2);

    let new_item = cache.get_item(item.get_key()).unwrap();
    assert!(!new_item.is_hit());
    assert_eq!(
        0,
        get_cache_item_count(),
        "PDOAdapter must clean up expired items"
    );
}

/// `provideDsnSQLite()`: a file, and `:memory:`.
#[test]
fn testDsnWithSQLite() {
    let dir = std::env::temp_dir().join(format!("sf-pdo-dsn-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("sf_sqlite_cache2");
    for (dsn, file) in [
        (format!("sqlite:{}", file.display()), Some(file)),
        ("sqlite::memory:".to_owned(), None),
    ] {
        let pool =
            PdoAdapter::create(ConnOrDsn::Dsn(dsn), b"", 0, Options::default(), None).unwrap();

        let mut item = pool.get_item(b"key").unwrap();
        item.set(Value::from("value"));
        assert!(pool.save(&item));
        if let Some(file) = file {
            let _ = std::fs::remove_file(file);
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}
