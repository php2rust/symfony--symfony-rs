//! Upstream: symfony/lock Tests/Store/MongoDbStoreTest.php
//!
//! The manager is this crate's `MongoDB` client; the `MongoDB\Client`,
//! `Database` and `Collection` mocks implement the store's traits and
//! check that each getter is called once. The tests need a server at
//! `MONGODB_URI` (and, as upstream's data providers, at
//! `mongodb://localhost/`) and skip without one (`setUpBeforeClass()`)
//! or without the variable;
//! they run one at a time.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_rustfony_lock::Key;
use php2rs_rustfony_lock::mongodb::{Bson, BulkWrite, Document, Manager, WriteConcern};
use php2rs_rustfony_lock::persisting_store_interface::PersistingStoreInterface as _;
use php2rs_rustfony_lock::store::mongo_db_store::{
    ClientInterface, CollectionInterface, DatabaseInterface, Mongo, MongoDbStore,
    MongoDbStoreOptions,
};

use crate::support::method;
use crate::{
    abstract_store_test_case as base, expiring_store_test_trait as expiring,
    fresh_key_test_trait as fresh,
};

const CLASS: &str = "Symfony\\Component\\Lock\\Tests\\Store\\MongoDbStoreTest";

/// `getClockDelay()`.
const CLOCK_DELAY: i32 = 250_000;

/// `setUpBeforeClass()`: the lock of the class's tests; `None` (the test
/// skips) when the server does not answer `ping`.
fn setup() -> Option<MutexGuard<'static, ()>> {
    static GUARD: Mutex<()> = Mutex::new(());
    if std::env::var("MONGODB_URI").unwrap_or_default().is_empty() {
        eprintln!("skipped: MONGODB_URI is not set");
        return None;
    }
    let manager = get_mongo_manager();
    if manager
        .execute_command("admin", Document::new().with("ping", 1))
        .is_err_and(|e| e.class == "ConnectionTimeoutException")
    {
        eprintln!("skipped: MongoDB server not found.");
        return None;
    }
    Some(GUARD.lock().unwrap_or_else(PoisonError::into_inner))
}

/// `getMongoManager()`.
fn get_mongo_manager() -> Manager {
    Manager::new(&std::env::var("MONGODB_URI").unwrap_or_default())
}

/// `['database' => $database, 'collection' => $collection]`.
fn options(database: Option<&str>, collection: Option<&str>) -> MongoDbStoreOptions {
    MongoDbStoreOptions {
        database: database.map(str::to_owned),
        collection: collection.map(str::to_owned),
        ..MongoDbStoreOptions::default()
    }
}

/// `getStore()`.
fn get_store() -> MongoDbStore {
    MongoDbStore::with_options(
        Mongo::Manager(Arc::new(get_mongo_manager())),
        options(Some("test"), Some("lock")),
    )
    .unwrap()
}

#[test]
fn testSave() {
    let Some(_guard) = setup() else { return };
    base::save(&get_store(), CLASS);
}

#[test]
fn testSaveWithDifferentResources() {
    let Some(_guard) = setup() else { return };
    base::save_with_different_resources(&get_store(), CLASS);
}

#[test]
fn testSaveWithDifferentKeysOnSameResources() {
    let Some(_guard) = setup() else { return };
    base::save_with_different_keys_on_same_resources(&get_store(), CLASS);
}

#[test]
fn testAnotherKeyCannotRefreshTheLock() {
    let Some(_guard) = setup() else { return };
    base::another_key_cannot_refresh_the_lock(&get_store(), CLASS);
}

#[test]
fn testSaveTwice() {
    let Some(_guard) = setup() else { return };
    base::save_twice(&get_store(), CLASS);
}

#[test]
fn testDeleteIsolated() {
    let Some(_guard) = setup() else { return };
    base::delete_isolated(&get_store(), CLASS);
}

#[test]
fn testExpiration() {
    let Some(_guard) = setup() else { return };
    expiring::expiration(&get_store(), CLOCK_DELAY);
}

#[test]
fn testAbortAfterExpiration() {
    let Some(_guard) = setup() else { return };
    expiring::abort_after_expiration(&get_store());
}

#[test]
fn testRefreshLock() {
    let Some(_guard) = setup() else { return };
    expiring::refresh_lock(&get_store(), CLOCK_DELAY);
}

#[test]
fn testSetExpiration() {
    let Some(_guard) = setup() else { return };
    expiring::set_expiration(&get_store());
}

#[test]
fn testExpiredLockCleaned() {
    let Some(_guard) = setup() else { return };
    expiring::expired_lock_cleaned(&get_store(), CLASS);
}

#[test]
fn testCreateIndex() {
    let Some(_guard) = setup() else { return };
    let store = get_store();
    store.create_ttl_index(0).unwrap();

    let manager = get_mongo_manager();
    let result = manager
        .execute_read_command("test", Document::new().with("listIndexes", "lock"))
        .unwrap();

    let indexes: Vec<&str> = result
        .iter()
        .filter_map(|index| index.get("name").and_then(Bson::as_str))
        .collect();
    assert!(indexes.contains(&"expires_at_1"), "{indexes:?}");
}

/// `testConstructionMethods($mongo, $options)`.
fn construction_methods(mongo: Mongo, options: MongoDbStoreOptions) {
    let key = Key::new(method("Store\\MongoDbStoreTest", "testConstructionMethods"));

    let store = MongoDbStore::with_options(mongo, options).unwrap();

    assert!(!store.exists(&key).unwrap());

    store.save(&key).unwrap();
    assert!(store.exists(&key).unwrap());

    store.delete(&key).unwrap();
    assert!(!store.exists(&key).unwrap());
}

#[test]
fn testConstructionMethods() {
    let Some(_guard) = setup() else { return };
    // provideConstructorArgs
    let cases = [
        (
            Mongo::Manager(Arc::new(get_mongo_manager())),
            options(Some("test"), Some("lock")),
        ),
        (
            Mongo::Uri("mongodb://localhost/test?collection=lock".to_owned()),
            options(None, None),
        ),
        (
            Mongo::Uri("mongodb://localhost/test".to_owned()),
            options(None, Some("lock")),
        ),
        (
            Mongo::Uri("mongodb://localhost/".to_owned()),
            options(Some("test"), Some("lock")),
        ),
    ];
    for (mongo, options) in cases {
        construction_methods(mongo, options);
    }
}

/// How many times a mock's getters were called.
#[derive(Debug, Default)]
struct Calls {
    manager: AtomicUsize,
    database_name: AtomicUsize,
    collection_name: AtomicUsize,
}

impl Calls {
    fn manager(&self) -> Arc<Manager> {
        self.manager.fetch_add(1, Ordering::SeqCst);
        Arc::new(get_mongo_manager())
    }

    fn database_name(&self) -> String {
        self.database_name.fetch_add(1, Ordering::SeqCst);
        "test".to_owned()
    }

    fn collection_name(&self) -> String {
        self.collection_name.fetch_add(1, Ordering::SeqCst);
        "lock".to_owned()
    }

    /// The counts of `getManager()`, `getDatabaseName()` and
    /// `getCollectionName()`.
    fn counts(&self) -> [usize; 3] {
        [
            self.manager.load(Ordering::SeqCst),
            self.database_name.load(Ordering::SeqCst),
            self.collection_name.load(Ordering::SeqCst),
        ]
    }
}

/// `$this->createMock(Client::class)`.
#[derive(Debug, Default)]
struct ClientMock(Calls);

impl ClientInterface for ClientMock {
    fn get_manager(&self) -> Arc<Manager> {
        self.0.manager()
    }
}

/// `$this->createMock(Database::class)`.
#[derive(Debug, Default)]
struct DatabaseMock(Calls);

impl DatabaseInterface for DatabaseMock {
    fn get_manager(&self) -> Arc<Manager> {
        self.0.manager()
    }

    fn get_database_name(&self) -> String {
        self.0.database_name()
    }
}

/// `$this->createMock(Collection::class)`.
#[derive(Debug, Default)]
pub struct CollectionMock(Calls);

impl CollectionInterface for CollectionMock {
    fn get_manager(&self) -> Arc<Manager> {
        self.0.manager()
    }

    fn get_database_name(&self) -> String {
        self.0.database_name()
    }

    fn get_collection_name(&self) -> String {
        self.0.collection_name()
    }
}

impl CollectionMock {
    /// `expects($this->once())` of the three getters.
    pub fn assert_each_called_once(&self) {
        assert_eq!([1, 1, 1], self.0.counts());
    }
}

#[test]
fn testConstructWithClient() {
    let Some(_guard) = setup() else { return };
    let client = Arc::new(ClientMock::default());

    construction_methods(
        Mongo::Client(Arc::clone(&client) as Arc<dyn ClientInterface>),
        options(Some("test"), Some("lock")),
    );
    assert_eq!([1, 0, 0], client.0.counts());
}

#[test]
fn testConstructWithDatabase() {
    let Some(_guard) = setup() else { return };
    let database = Arc::new(DatabaseMock::default());

    construction_methods(
        Mongo::Database(Arc::clone(&database) as Arc<dyn DatabaseInterface>),
        options(None, Some("lock")),
    );
    assert_eq!([1, 1, 0], database.0.counts());
}

#[test]
fn testConstructWithCollection() {
    let Some(_guard) = setup() else { return };
    let collection = Arc::new(CollectionMock::default());

    construction_methods(
        Mongo::Collection(Arc::clone(&collection) as Arc<dyn CollectionInterface>),
        options(None, None),
    );
    collection.assert_each_called_once();
}

#[test]
fn testUriPrecedence() {
    let Some(_guard) = setup() else { return };
    let store = MongoDbStore::with_options(
        Mongo::Uri("mongodb://localhost/test_uri?collection=lock_uri".to_owned()),
        options(Some("test_option"), Some("lock_option")),
    )
    .unwrap();

    let options = store.options();

    assert_eq!(Some("test_uri"), options.database.as_deref());
    assert_eq!(Some("lock_uri"), options.collection.as_deref());
}

#[test]
fn testInvalidConstructionMethods() {
    let Some(_guard) = setup() else { return };
    // provideInvalidConstructorArgs
    let manager = Arc::new(get_mongo_manager());
    let cases = [
        (
            Mongo::Manager(Arc::clone(&manager)),
            options(None, Some("lock")),
        ),
        (
            Mongo::Manager(Arc::clone(&manager)),
            options(Some("test"), None),
        ),
        (
            Mongo::Uri("mongodb://localhost/?collection=lock".to_owned()),
            options(None, None),
        ),
        (
            Mongo::Uri("mongodb://localhost/test".to_owned()),
            options(None, None),
        ),
        (
            Mongo::Uri("mongodb://localhost/".to_owned()),
            options(None, None),
        ),
    ];
    for (mongo, options) in cases {
        let e = MongoDbStore::with_options(mongo, options).unwrap_err();
        assert!(
            e.is_a("Symfony\\Component\\Lock\\Exception\\InvalidArgumentException"),
            "{e:?}"
        );
    }
}

#[test]
fn testUriCollectionStrip() {
    let Some(_guard) = setup() else { return };
    // provideUriCollectionStripArgs
    let cases = [
        (
            "mongodb://localhost/?collection=lock",
            options(Some("test"), None),
            "mongodb://localhost/",
        ),
        (
            "mongodb://localhost/",
            options(Some("test"), Some("lock")),
            "mongodb://localhost/",
        ),
        (
            "mongodb://localhost/test?collection=lock",
            options(None, None),
            "mongodb://localhost/test",
        ),
        (
            "mongodb://localhost/test",
            options(None, Some("lock")),
            "mongodb://localhost/test",
        ),
        (
            "mongodb://localhost/?collection=lock&replicaSet=repl",
            options(Some("test"), None),
            "mongodb://localhost/?replicaSet=repl",
        ),
        (
            "mongodb://localhost/?replicaSet=repl",
            options(Some("test"), Some("lock")),
            "mongodb://localhost/?replicaSet=repl",
        ),
        (
            "mongodb://localhost/test?collection=lock&replicaSet=repl",
            options(None, None),
            "mongodb://localhost/test?replicaSet=repl",
        ),
        (
            "mongodb://localhost/test?replicaSet=repl",
            options(None, Some("lock")),
            "mongodb://localhost/test?replicaSet=repl",
        ),
        (
            "mongodb://localhost/test?readPreferenceTags=dc:foo&collection=lock&readPreferenceTags=dc:bar",
            options(None, None),
            "mongodb://localhost/test?readPreferenceTags=dc:foo&readPreferenceTags=dc:bar",
        ),
        (
            "mongodb://localhost?foo_collection=x&collection=lock&bar_collection=x#collection=x",
            options(Some("test"), None),
            "mongodb://localhost?foo_collection=x&bar_collection=x#collection=x",
        ),
        (
            "mongodb://localhost?collection=lock&foo_collection=x&bar_collection=x#collection=x",
            options(Some("test"), None),
            "mongodb://localhost?foo_collection=x&bar_collection=x#collection=x",
        ),
        (
            "mongodb://localhost?foo_collection=x&bar_collection=x&collection=lock#collection=x",
            options(Some("test"), None),
            "mongodb://localhost?foo_collection=x&bar_collection=x#collection=x",
        ),
        (
            "mongodb://user:?collection=a@localhost?collection=lock",
            options(Some("test"), None),
            "mongodb://user:?collection=a@localhost",
        ),
        (
            "mongodb://user:&collection=a@localhost/?collection=lock",
            options(Some("test"), None),
            "mongodb://user:&collection=a@localhost/",
        ),
    ];
    for (uri, options, driver_uri) in cases {
        let store = MongoDbStore::with_options(Mongo::Uri(uri.to_owned()), options).unwrap();

        assert_eq!(Some(driver_uri), store.uri(), "{uri}");
    }
}

#[test]
fn testExistsOnFreshKeyDoesNotCreateState() {
    let Some(_guard) = setup() else { return };
    fresh::exists_on_fresh_key_does_not_create_state(&get_store());
}

#[test]
fn testDeleteOnFreshKeyDoesNotCreateState() {
    let Some(_guard) = setup() else { return };
    fresh::delete_on_fresh_key_does_not_create_state(&get_store());
}

#[test]
fn testPutOffExpirationOnFreshKeyThrows() {
    let Some(_guard) = setup() else { return };
    expiring::put_off_expiration_on_fresh_key_throws(&get_store(), CLASS);
}

/// `unserialize(serialize($key))` is a key of the same data, and the other
/// process a second store that has not connected to MongoDB yet.
#[test]
fn testExistsWithSharedKey() {
    let Some(_guard) = setup() else { return };
    let uri = "mongodb://localhost/test?collection=lock";
    let new_store = || {
        MongoDbStore::with_options(Mongo::Uri(uri.to_owned()), MongoDbStoreOptions::default())
            .unwrap()
    };
    let key = Key::new(method("Store\\MongoDbStoreTest", "testExistsWithSharedKey"));

    let store = new_store();
    store.save(&key).unwrap();

    let shared = Key::unserialize_data(&key.serialize_data().unwrap()).unwrap();
    assert!(new_store().exists(&shared).unwrap());

    store.delete(&key).unwrap();
}

/// `['database' => 'test', 'collection' => 'lock_without_index',
/// 'gcProbability' => 0.0]`: this collection has no TTL index, so that
/// `MongoDB` doesn't remove the expired locks.
fn store_without_index() -> MongoDbStore {
    MongoDbStore::with_options(
        Mongo::Manager(Arc::new(get_mongo_manager())),
        MongoDbStoreOptions {
            gc_probability: 0.0,
            ..options(Some("test"), Some("lock_without_index"))
        },
    )
    .unwrap()
}

/// `expireLocks('test.lock_without_index')`.
fn expire_locks() {
    let mut write = BulkWrite::new();
    write.update_many(
        Document::new(),
        Document::new().with(
            "$set",
            Document::new().with("expires_at", Bson::DateTime(0)),
        ),
    );
    get_mongo_manager()
        .execute_bulk_write("test.lock_without_index", &write, WriteConcern::Default)
        .unwrap();
}

#[test]
fn testRefreshDoesNotTakeOverTheExpiredLockOfAnotherOwner() {
    let Some(_guard) = setup() else { return };
    let store = store_without_index();
    let resource = method(
        "Store\\MongoDbStoreTest",
        "testRefreshDoesNotTakeOverTheExpiredLockOfAnotherOwner",
    );
    let key = Key::new(&resource);
    let other = Key::new(&resource);
    store.save(&key).unwrap();
    expire_locks();
    store.save(&other).unwrap();
    expire_locks();

    let result = store.put_off_expiration(&key, 30.0);
    let exists = store.exists(&key);
    store.delete(&other).unwrap();

    let e = result.expect_err("The lock of another owner should not be refreshed.");
    assert!(e.is_conflicted(), "{e:?}");
    assert!(!exists.unwrap());
}

#[test]
fn testRefreshAnExpiredLockThatNobodyElseAcquired() {
    let Some(_guard) = setup() else { return };
    let store = store_without_index();
    let key = Key::new(method(
        "Store\\MongoDbStoreTest",
        "testRefreshAnExpiredLockThatNobodyElseAcquired",
    ));
    store.save(&key).unwrap();
    expire_locks();
    assert!(!store.exists(&key).unwrap());

    store.put_off_expiration(&key, 30.0).unwrap();

    assert!(store.exists(&key).unwrap());
    store.delete(&key).unwrap();
}
