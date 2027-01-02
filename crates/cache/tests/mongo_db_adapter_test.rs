//! MongoDbAdapterTest.php at symfony/cache, whose own tests are generic
//! over the pool: MongoDbTagAwareAdapterTest.php extends the class
//! (`mongo_db_tag_aware_adapter_test`). The other tests are those of
//! AdapterTestCase.php (`adapter_test_case`).
//!
//! The tests need a server at `MONGODB_URI` and skip without the variable
//! or when the server does not answer (`setUpBeforeClass()`); they run one
//! at a time, as they share one collection. `testCollectionReadsRawBson` is
//! `n/a`: a Rust collection has no `typeMap` and no codec.
//!
//! Upstream: symfony/cache Tests/Adapter/MongoDbAdapterTest.php Tests/Adapter/AdapterTestCase.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_cache::AdapterInterface;
use php2rs_rustfony_cache::cache_item::SharedPsrClock;
use php2rs_rustfony_cache::exception::{Exception, Kind};
use php2rs_rustfony_cache::mongo_db_adapter::{Mongo, MongoDbAdapter, Options};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable, Ttl};
use symfony_clock::MockClock;
use symfony_php_mongodb::{Bson, BulkWrite, ClientInterface, Document, Manager, WriteConcern};

use crate::adapter_test_case::{self as cases, time_sensitive};

const DATABASE: &str = "symfony_cache_test";
const COLLECTION: &str = "cache";

/// A subclass of `MongoDbAdapterTest`, or the class itself.
pub trait MongoCase: cases::Case {
    /// `str_replace('\\', '.', static::class)`.
    const NAMESPACE: &'static str;

    /// `createAdapter($mongo, $namespace, $defaultLifetime, $options,
    /// $clock)`.
    fn create_adapter(
        mongo: Mongo,
        namespace: &str,
        default_lifetime: i64,
        options: Options,
        clock: Option<SharedPsrClock>,
    ) -> Result<Self::Pool, Throwable>;

    /// `$adapter->setup()`.
    fn setup(adapter: &Self::Pool);
}

/// `self::OPTIONS`.
fn options() -> Options {
    Options {
        database: Some(DATABASE.to_owned()),
        collection: Some(COLLECTION.to_owned()),
        ..Options::default()
    }
}

fn uri() -> String {
    std::env::var("MONGODB_URI").unwrap_or_default()
}

fn manager() -> Manager {
    Manager::new(&uri())
}

/// `new Client(getenv('MONGODB_URI'))`.
#[derive(Debug)]
struct Client(Arc<Manager>);

impl ClientInterface for Client {
    fn get_manager(&self) -> Arc<Manager> {
        Arc::clone(&self.0)
    }
}

fn client() -> Mongo {
    Mongo::Client(Arc::new(Client(Arc::new(manager()))))
}

/// `setUpBeforeClass()` and `setUp()`: a clean collection, indexes
/// included; `None` (the test skips) without a server.
pub fn setup() -> Option<MutexGuard<'static, ()>> {
    static GUARD: Mutex<()> = Mutex::new(());
    if uri().is_empty() {
        eprintln!("skipped: MONGODB_URI is not set");
        return None;
    }
    if let Err(e) = manager().execute_command(DATABASE, Document::new().with("ping", 1)) {
        eprintln!("skipped: MongoDB server not reachable: {e}");
        return None;
    }
    let guard = GUARD.lock().unwrap_or_else(PoisonError::into_inner);
    // a server before 7.0 refuses to drop a collection that does not exist
    let _ = manager().execute_command(DATABASE, Document::new().with("drop", COLLECTION));
    Some(guard)
}

/// `createCachePool($defaultLifetime)`.
pub fn create_pool<C: MongoCase>(default_lifetime: i64) -> C::Pool {
    C::create_adapter(client(), C::NAMESPACE, default_lifetime, options(), None).unwrap()
}

fn find(filter: Document) -> Vec<Document> {
    manager()
        .execute_query(&format!("{DATABASE}.{COLLECTION}"), filter, None, None)
        .unwrap()
}

/// `findOne()`: the single stored document.
pub fn find_one() -> Document {
    let documents = find(Document::new());
    assert_eq!(1, documents.len());
    documents[0].clone()
}

/// `isPruned($cache, $name)`: no document whose id ends with the name.
pub fn is_pruned(name: &[u8]) -> bool {
    let name = php2rs_compatibility_tools::regex::preg_quote(name, None);
    let pattern = format!(":{}$", String::from_utf8_lossy(&name));
    find(Document::new().with("_id", Bson::Regex(pattern, String::new()))).is_empty()
}

/// `listIndexes()[$name]`.
pub fn index(name: &str) -> Document {
    manager()
        .execute_read_command(DATABASE, Document::new().with("listIndexes", COLLECTION))
        .unwrap()
        .into_iter()
        .find(|index| index.get("name").and_then(Bson::as_str) == Some(name))
        .expect("the index")
}

/// `{$field: {$exists: true}}`.
pub fn exists(field: &str) -> Bson {
    Bson::Document(Document::new().with(field, Document::new().with("$exists", true)))
}

/// `$cache->save($cache->getItem($key)->set($value)->expiresAfter($ttl))`.
pub fn save<P: CacheItemPoolInterface<Item = php2rs_rustfony_cache::CacheItem>>(
    cache: &P,
    key: &[u8],
    value: &str,
    ttl: Option<i64>,
) -> bool {
    let mut item = cache.get_item(key).unwrap();
    item.set(Value::from(value));
    item.expires_after(ttl.map(Ttl::Seconds));
    cache.save(&item)
}

/// `dsn()`: the database and the collection added to the server URI, which
/// may already carry a path and query parameters such as `replicaSet`.
fn dsn() -> String {
    let uri = uri();
    let (hosts, query) = uri.split_once('?').unwrap_or((&uri, ""));
    let query = if query.is_empty() {
        String::new()
    } else {
        format!("{query}&")
    };
    format!(
        "{}/{DATABASE}?{query}collection={COLLECTION}",
        hosts.trim_end_matches('/')
    )
}

pub fn create_connection_from_dsn_accepts_database_and_collection<C: MongoCase>() {
    let adapter = C::create_adapter(Mongo::Dsn(dsn()), "", 0, Options::default(), None).unwrap();

    let mut item = adapter.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    assert!(adapter.save(&item));
    assert_eq!(Value::from("bar"), adapter.get_item(b"foo").unwrap().get());
}

pub fn expiry_uses_injected_clock<C: MongoCase>() {
    let clock = Arc::new(MockClock::new("now", None).unwrap());
    let adapter =
        C::create_adapter(client(), C::NAMESPACE, 0, options(), Some(clock.clone())).unwrap();

    save(&adapter, b"foo", "bar", Some(10));

    assert!(adapter.has_item(b"foo").unwrap());

    clock.sleep(20.0).unwrap();

    assert!(!adapter.has_item(b"foo").unwrap());
    assert!(!adapter.get_item(b"foo").unwrap().is_hit());
}

pub fn clear_only_removes_the_namespace_prefix<C: MongoCase>() {
    let cache = create_pool::<C>(0);
    let namespace = C::NAMESPACE;

    let mut item = cache.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    cache.save(&item);

    // an id holding the namespace anywhere but at the start, as another pool would write
    let other = format!("other.{namespace}:foo");
    let mut bulk = BulkWrite::new();
    bulk.insert(
        Document::new()
            .with("_id", other.as_str())
            .with("data", "kept"),
    );
    manager()
        .execute_bulk_write(
            &format!("{DATABASE}.{COLLECTION}"),
            &bulk,
            WriteConcern::Default,
        )
        .unwrap();

    assert!(cache.clear());
    assert!(!cache.get_item(b"foo").unwrap().is_hit());
    assert_eq!(1, find(Document::new().with("_id", other.as_str())).len());
}

pub fn expiration_is_stored_as_a_date<C: MongoCase>() {
    let _clock = time_sensitive();
    let cache = create_pool::<C>(0);

    save(&cache, b"foo", "bar", Some(300));

    let document = find_one();
    let Some(Bson::DateTime(milliseconds)) = document.get("expires_at") else {
        panic!("not a date: {document:?}");
    };
    let expected = 1_700_000_000 + 300;
    assert!((milliseconds / 1000 - expected).abs() <= 5);
}

pub fn item_without_lifetime_is_stored_without_expiration<C: MongoCase>() {
    let cache = create_pool::<C>(0);

    let mut item = cache.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    cache.save(&item);

    // no "expires_at" at all, so the partial TTL index does not index the item
    assert_eq!(None, find_one().get("expires_at"));
}

pub fn namespace_longer_than_the_max_id_length_is_rejected<C: MongoCase>() {
    let result = C::create_adapter(client(), &"a".repeat(1500), 0, options(), None);
    let Err(error) = result else {
        panic!("the namespace is accepted");
    };
    let e = Exception::of(&*error).expect("a cache exception");
    assert_eq!(Kind::InvalidArgument, e.kind);
    assert!(e.message.contains("Namespace must be"), "{}", e.message);
}

pub fn setup_creates_ttl_index<C: MongoCase>() {
    let adapter = create_pool::<C>(0);
    assert!(adapter.prune_pool().is_some(), "a PruneableInterface");
    C::setup(&adapter);

    let index = index("expires_at_1");
    assert_eq!(
        Some(0),
        index.get("expireAfterSeconds").and_then(Bson::as_i64)
    );
    assert_eq!(
        Some(&exists("expires_at")),
        index.get("partialFilterExpression")
    );
}

/// `MongoDbAdapterTest`.
struct Case;

impl cases::Case for Case {
    type Pool = MongoDbAdapter;

    const LABEL: &'static str = "mongodb";

    fn create(_: &[u8], default_lifetime: i64) -> MongoDbAdapter {
        create_pool::<Self>(default_lifetime)
    }
}

impl MongoCase for Case {
    const NAMESPACE: &'static str = "Symfony.Component.Cache.Tests.Adapter.MongoDbAdapterTest";

    fn create_adapter(
        mongo: Mongo,
        namespace: &str,
        default_lifetime: i64,
        options: Options,
        clock: Option<SharedPsrClock>,
    ) -> Result<MongoDbAdapter, Throwable> {
        MongoDbAdapter::create(
            mongo,
            namespace.as_bytes(),
            default_lifetime,
            options,
            None,
            clock,
        )
    }

    fn setup(adapter: &MongoDbAdapter) {
        adapter.setup().unwrap();
    }
}

impl cases::PruneCase for Case {
    fn is_pruned(_: &MongoDbAdapter, name: &[u8]) -> bool {
        is_pruned(name)
    }
}

#[test]
fn testGet() {
    let Some(_guard) = setup() else { return };
    cases::test_get::<Case>();
}

#[test]
fn testRecursiveGet() {
    let Some(_guard) = setup() else { return };
    cases::test_recursive_get::<Case>();
}

#[test]
fn testDontSaveWhenAskedNotTo() {
    let Some(_guard) = setup() else { return };
    cases::test_dont_save_when_asked_not_to::<Case>();
}

#[test]
fn testGetMetadata() {
    let Some(_guard) = setup() else { return };
    cases::test_get_metadata::<Case>();
}

#[test]
fn testGetReportsFailedSaves() {
    let Some(_guard) = setup() else { return };
    cases::test_get_reports_failed_saves::<Case>();
}

#[test]
fn testExpiration() {
    let Some(_guard) = setup() else { return };
    cases::test_expiration::<Case>();
}

#[test]
fn testNotUnserializable() {
    let Some(_guard) = setup() else { return };
    cases::test_not_unserializable::<Case>();
}

#[test]
fn testPrune() {
    let Some(_guard) = setup() else { return };
    cases::test_prune::<Case>();
}

#[test]
fn testClearPrefix() {
    let Some(_guard) = setup() else { return };
    cases::test_clear_prefix::<Case>();
}

#[test]
fn testClearPrefixWithUnderscore() {
    let Some(_guard) = setup() else { return };
    cases::test_clear_prefix_with_underscore::<Case>();
}

#[test]
fn testClearWithInvalidPrefix() {
    let Some(_guard) = setup() else { return };
    cases::test_clear_with_invalid_prefix::<Case>();
}

#[test]
fn testWeirdDataMatchingMetadataWrappedValues() {
    let Some(_guard) = setup() else { return };
    cases::test_weird_data_matching_metadata_wrapped_values::<Case>();
}

#[test]
fn testInvalidKeyWithoutAssertions() {
    let Some(_guard) = setup() else { return };
    cases::test_invalid_key_without_assertions::<Case>();
}

#[test]
fn testNullByteInKey() {
    let Some(_guard) = setup() else { return };
    cases::test_null_byte_in_key::<Case>();
}

#[test]
fn testNumericKeysWorkAfterMemoryLeakPrevention() {
    let Some(_guard) = setup() else { return };
    cases::test_numeric_keys_work_after_memory_leak_prevention::<Case>();
}

#[test]
fn testErrorsDontInvalidate() {
    let Some(_guard) = setup() else { return };
    cases::test_errors_dont_invalidate::<Case>();
}

#[test]
fn testNamespaces() {
    let Some(_guard) = setup() else { return };
    cases::test_namespaces::<Case>();
}

#[test]
fn testDeleteItemsKeepsDeferredItemsWhenAKeyIsInvalid() {
    let Some(_guard) = setup() else { return };
    cases::test_delete_items_keeps_deferred_items_when_a_key_is_invalid::<Case>();
}

#[test]
fn testDefaultLifeTime() {
    let Some(_guard) = setup() else { return };
    cases::test_default_life_time::<Case>();
}

#[test]
fn testClearWithSubNamespaceContainingSql() {
    let Some(_guard) = setup() else { return };
    cases::test_clear_with_sub_namespace_containing_sql::<Case>();
}

#[test]
fn testClearWithSubNamespaceContainingLikeWildcards() {
    let Some(_guard) = setup() else { return };
    cases::test_clear_with_sub_namespace_containing_like_wildcards::<Case>();
}

#[test]
fn testCreateConnectionFromDsnAcceptsDatabaseAndCollection() {
    let Some(_guard) = setup() else { return };
    create_connection_from_dsn_accepts_database_and_collection::<Case>();
}

#[test]
fn testExpiryUsesInjectedClock() {
    let Some(_guard) = setup() else { return };
    expiry_uses_injected_clock::<Case>();
}

#[test]
fn testClearOnlyRemovesTheNamespacePrefix() {
    let Some(_guard) = setup() else { return };
    clear_only_removes_the_namespace_prefix::<Case>();
}

#[test]
fn testExpirationIsStoredAsADate() {
    let Some(_guard) = setup() else { return };
    expiration_is_stored_as_a_date::<Case>();
}

#[test]
fn testItemWithoutLifetimeIsStoredWithoutExpiration() {
    let Some(_guard) = setup() else { return };
    item_without_lifetime_is_stored_without_expiration::<Case>();
}

#[test]
fn testNamespaceLongerThanTheMaxIdLengthIsRejected() {
    let Some(_guard) = setup() else { return };
    namespace_longer_than_the_max_id_length_is_rejected::<Case>();
}

#[test]
fn testSetupCreatesTtlIndex() {
    let Some(_guard) = setup() else { return };
    setup_creates_ttl_index::<Case>();
}
