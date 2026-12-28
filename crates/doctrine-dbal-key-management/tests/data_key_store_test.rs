//! Port of `DataKeyStoreTest`.
//!
//! Upstream: symfony/doctrine-dbal-key-management Tests/DataKeyStoreTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::url::bin2hex;
use php2rs_compatibility_tools::value::{
    Key, PhpArray, PhpString, Thrown, Value, clock, php_array,
};
use php2rs_rustfony_doctrine_dbal_key_management::{DataKeyStore, DataKeyStoreOptions};
use php2rust_doctrine_dbal::driver::poll_now;
use php2rust_doctrine_dbal::logging::Middleware;
use php2rust_doctrine_dbal::schema::{AbstractSchemaManager as _, Schema, Table};
use php2rust_doctrine_dbal::types::Types;
use php2rust_doctrine_dbal::{
    Configuration, Connection, DriverManager, Exception, ParameterType, ParameterTypes,
    WrapperParameterType,
};
use rstest::rstest;
use symfony_clock::{DatePoint, MockClock, PsrClockInterface};
use symfony_key_management::container::KmsLocator;
use symfony_key_management::exception::{
    DATA_KEY_NOT_FOUND, DECRYPTION_FAILED, INVALID_ARGUMENT, LOGIC, Result,
};
use symfony_key_management::key_loader::InMemoryKeyLoader;
use symfony_key_management::local::SealedBoxKms;
use symfony_key_management::test::InMemoryKms;
use symfony_key_management::{
    Ciphertext, DataKey, DataKeyGeneratorInterface as _, DataKeyHandle, DataKeyStoreInterface as _,
    DecrypterInterface as _, EncrypterInterface as _, EnvelopeDecrypterInterface as _,
    EnvelopeEncrypterInterface as _, KmsInterface, RewrappableDataKeyStoreInterface as _,
    StoredDataKey, StoredEnvelopeEncrypter,
};
use symfony_uid::AbstractUid as _;
use symfony_uid::uuid::{Static, Uuid, UuidClass};

use crate::support::{assert_throws, assert_throws_message, box_keypair, open_ssl_kms, random_key};

const SECRET: &[u8] = b"secret";
const TABLE: &str = DataKeyStore::DEFAULT_TABLE;
const BINARY: ParameterType = ParameterType::Binary;
const STRING: ParameterType = ParameterType::String;

fn run<T>(future: impl Future<Output = Result<T, Exception>>) -> T {
    poll_now(future).unwrap().unwrap()
}

fn connect(config: Option<Configuration>) -> Arc<Connection> {
    let params = php_array!["driver" => "pdo_sqlite", "memory" => true];
    Arc::new(DriverManager::get_connection(params, config).unwrap())
}

/// What a test has: `$this->connection` and the helper methods.
struct Fixture {
    connection: Arc<Connection>,
}

type Client = Arc<dyn KmsInterface>;

fn setup() -> Fixture {
    Fixture {
        connection: connect(None),
    }
}

/// The named arguments of `store()`.
struct Arguments {
    clients: Vec<(&'static str, Client)>,
    client: &'static str,
    secrets: Vec<&'static str>,
    options: DataKeyStoreOptions,
}

impl Default for Arguments {
    fn default() -> Self {
        Self {
            clients: vec![("default", in_memory_kms())],
            client: "default",
            secrets: vec!["secret"],
            options: DataKeyStoreOptions::default(),
        }
    }
}

impl Arguments {
    fn client(kms: &Arc<impl KmsInterface + 'static>) -> Self {
        Self {
            clients: vec![("default", Arc::clone(kms) as Client)],
            ..Self::default()
        }
    }

    fn secrets(mut self, secrets: &[&'static str]) -> Self {
        self.secrets = secrets.to_vec();
        self
    }

    fn max_age(seconds: Option<i64>) -> Self {
        Self::options(DataKeyStoreOptions {
            max_age_seconds: seconds,
            ..Default::default()
        })
    }

    fn options(options: DataKeyStoreOptions) -> Self {
        Self {
            options,
            ..Self::default()
        }
    }

    /// `new InMemoryKms('aws')` as the client of a store that binds the
    /// context.
    fn binding() -> Self {
        let mut arguments = Self::client(&Arc::new(InMemoryKms::named("aws")));
        arguments.options.bind_wrapping_context = true;
        arguments
    }
}

fn in_memory_kms() -> Client {
    Arc::new(InMemoryKms::new().unwrap())
}

impl Fixture {
    /// `$this->reopen(…)`.
    fn try_reopen(&self, arguments: Arguments) -> Result<DataKeyStore> {
        DataKeyStore::new(
            Arc::clone(&self.connection),
            Arc::new(KmsLocator::new(arguments.clients)),
            arguments.client,
            "app",
            arguments.secrets,
            arguments.options,
        )
    }

    fn reopen(&self, arguments: Arguments) -> DataKeyStore {
        self.try_reopen(arguments).unwrap()
    }

    /// `$this->store(…)`.
    fn store(&self, arguments: Arguments) -> DataKeyStore {
        let store = self.reopen(arguments);
        store.create_table().unwrap();
        store
    }

    fn default_store(&self) -> DataKeyStore {
        self.store(Arguments::default())
    }

    fn execute(&self, sql: &str, params: &[(&[u8], ParameterType)]) {
        let types: ParameterTypes = (0_i64..)
            .zip(params)
            .map(|(i, (_, ty))| (Key::Int(i), WrapperParameterType::Parameter(*ty)))
            .collect();
        let params = PhpArray::list(params.iter().map(|(value, _)| Value::string(*value)));
        run(self.connection.execute_statement(sql, &params, &types));
    }

    fn delete_all(&self) {
        self.execute(&format!("DELETE FROM {TABLE}"), &[]);
    }

    /// `$this->connection->fetchAssociative('SELECT * FROM …')`.
    fn row(&self) -> PhpArray {
        run(self.connection.fetch_associative(
            &format!("SELECT * FROM {TABLE}"),
            &PhpArray::new(),
            &ParameterTypes::new(),
        ))
        .unwrap()
    }

    fn insert(&self, row: &StoredDataKey) {
        let types: ParameterTypes = ["id", "key_material", "binding"]
            .map(|name| (Key::from(name), WrapperParameterType::Parameter(BINARY)))
            .into_iter()
            .collect();
        run(self.connection.insert(
            TABLE,
            &php_array![
                "id" => Value::String(row.reference.clone()),
                "scope" => Value::String(row.scope.clone()),
                "key_material" => Value::String(row.wrapped.blob.clone()),
                "master_key_id" => Value::String(row.wrapped.key_id.clone()),
                "client" => Value::String(row.client.clone()),
                "binding" => Value::String(row.binding.clone()),
            ],
            &types,
        ));
    }

    /// `$this->plant($scope, $wrapped, $key)`.
    fn plant(&self, scope: &[u8], wrapped: Ciphertext, key: &[u8]) -> PhpString {
        let reference = reference_of(clock::time() + 1);
        let binding = StoredDataKey::binding_for(
            reference.as_bytes(),
            scope,
            key,
            b"not the secret of the store",
        );
        let row = StoredDataKey::new(reference.clone(), scope, wrapped, "default", binding);
        self.insert(&row);
        reference
    }

    /// `$this->bindAsV1($handle, $scope, $secret)`: gives the row the
    /// binding that 8.2.0 stored.
    fn bind_as_v1(&self, handle: &DataKeyHandle, scope: &[u8], secret: &[u8]) -> PhpString {
        let reference = handle.reference.as_bytes();
        let binding = handle
            .use_key(|key| Ok(StoredDataKey::v1_binding_for(reference, scope, key, secret)))
            .unwrap();
        self.execute(
            &format!("UPDATE {TABLE} SET binding = ? WHERE id = ?"),
            &[(binding.as_bytes(), BINARY), (reference, BINARY)],
        );
        handle.reference.clone()
    }

    /// `$this->age($store, $scope, $seconds)`.
    fn age(&self, store: &DataKeyStore, scope: &[u8], seconds: i64) -> PhpString {
        let handle = store.current(scope).unwrap();
        let backdated = reference_of(clock::time() - seconds);
        let binding = binding_of(&handle, backdated.as_bytes(), scope);
        self.execute(
            &format!("UPDATE {TABLE} SET id = ?, binding = ? WHERE id = ?"),
            &[
                (backdated.as_bytes(), BINARY),
                (binding.as_bytes(), BINARY),
                (handle.reference.as_bytes(), BINARY),
            ],
        );
        backdated
    }

    /// Moves a row to the scope `user.phone`.
    fn move_to_phone(&self, reference: &PhpString) {
        self.execute(
            &format!("UPDATE {TABLE} SET scope = ? WHERE id = ?"),
            &[(b"user.phone", STRING), (reference.as_bytes(), BINARY)],
        );
    }

    fn row_count(&self) -> usize {
        let count = run(self.connection.fetch_one(
            &format!("SELECT COUNT(*) FROM {TABLE}"),
            &PhpArray::new(),
            &ParameterTypes::new(),
        ));
        count
            .unwrap()
            .to_php_string()
            .unwrap()
            .to_string_lossy()
            .parse()
            .unwrap()
    }

    /// `self::keyMaterialOf($this->connection)`, which the test KMS makes
    /// of text.
    fn key_material(&self) -> String {
        let row = self.row();
        let material = match row.get(&Key::from("key_material")).unwrap() {
            Value::Resource(stream) => {
                php2rs_compatibility_tools::value::stream::stream_get_contents(stream, None, -1)
                    .unwrap()
            }
            value => value.to_php_string(),
        };
        material.unwrap().to_string_lossy().into_owned()
    }
}

/// `UuidV7::generate()` of a time, as bytes.
fn reference_of(timestamp: i64) -> PhpString {
    let time = DatePoint::create_from_timestamp(timestamp).unwrap();
    let uuid = Uuid::generate_v7(Some(&time)).unwrap();
    let uuid = Uuid::from_rfc4122(Static::Class(UuidClass::V7), uuid.as_bytes()).unwrap();
    PhpString::from(uuid.to_binary())
}

fn uuid_of(reference: &PhpString) -> Uuid {
    Uuid::from_binary(Static::Class(UuidClass::Uuid), reference.as_bytes()).unwrap()
}

fn binding_of(handle: &DataKeyHandle, reference: &[u8], scope: &[u8]) -> PhpString {
    handle
        .use_key(|key| Ok(StoredDataKey::binding_for(reference, scope, key, SECRET)))
        .unwrap()
}

fn plaintext_of(handle: &DataKeyHandle) -> Vec<u8> {
    handle.use_key(|key| Ok(key.to_vec())).unwrap()
}

/// `$store->current($scope)->reference`.
fn current(store: &DataKeyStore, scope: &[u8]) -> PhpString {
    store.current(scope).unwrap().reference.clone()
}

fn only_row(store: &DataKeyStore) -> StoredDataKey {
    store.all(None).unwrap().remove(0)
}

/// A store and an encrypter on it.
fn with_encrypter(store: DataKeyStore) -> (Arc<DataKeyStore>, StoredEnvelopeEncrypter) {
    let store = Arc::new(store);
    let encrypter = StoredEnvelopeEncrypter::new(store.clone(), None);
    (store, encrypter)
}

type Queries = Arc<Mutex<Vec<String>>>;

struct SqlLogger(Queries);

impl psr_log::LoggerInterface for SqlLogger {
    fn log(&self, _level: psr_log::LogLevel, _message: &str, context: psr_log::Context) {
        for (key, value) in &context {
            if key == "sql"
                && let psr_log::ContextValue::Value(value) = value
            {
                let sql = value.to_php_string().unwrap();
                self.0
                    .lock()
                    .unwrap()
                    .push(sql.to_string_lossy().into_owned());
            }
        }
    }
}

/// `$this->recordQueries($queries)`.
fn recording() -> (Fixture, Queries) {
    let queries = Queries::default();
    let mut config = Configuration::new();
    let logger = SqlLogger(Arc::clone(&queries));
    config.set_middlewares(vec![Arc::new(Middleware::new(Arc::new(logger)))]);
    let connection = connect(Some(config));
    (Fixture { connection }, queries)
}

/// The queries since the last call.
fn taken(queries: &Queries) -> Vec<String> {
    std::mem::take(&mut *queries.lock().unwrap())
}

#[test]
fn testCreateTableThenStoreAndReadBackAKey() {
    let store = setup().default_store();
    let handle = store.current(b"user.email").unwrap();
    let plaintext = plaintext_of(&handle);
    store.forget();

    // the row must survive a round trip through the database
    assert_eq!(
        plaintext,
        plaintext_of(&store.get(handle.reference.as_bytes()).unwrap())
    );
}

#[test]
fn testTheTableHoldsSixColumnsAndNothingMore() {
    let fixture = setup();
    fixture.default_store().current(b"user.email").unwrap();

    assert_eq!(
        [
            "id",
            "scope",
            "key_material",
            "master_key_id",
            "client",
            "binding"
        ]
        .map(Key::from)
        .to_vec(),
        fixture.row().keys().cloned().collect::<Vec<_>>()
    );
}

#[test]
fn testAScopeLongerThanItsColumnIsRefused() {
    let store = setup().default_store();
    store.current(&[b's'; 191]).unwrap();

    assert_throws_message(
        INVALID_ARGUMENT,
        "A scope is at most 191 bytes long, 192 given.",
        store.current(&[b's'; 192]),
    );
}

#[test]
fn testRotatingAScopeLongerThanItsColumnIsRefused() {
    let store = setup().default_store();

    assert_throws(INVALID_ARGUMENT, store.rotate(&[b's'; 192]));
}

#[test]
fn testTheReferenceStoredIsATimeOrderedUuid() {
    let reference = current(&setup().default_store(), b"user.email");

    assert_eq!(16, reference.len());
    assert_eq!(UuidClass::V7, uuid_of(&reference).class());
}

#[test]
fn testTheSameScopeReusesItsRow() {
    let fixture = setup();
    let store = fixture.default_store();

    assert_eq!(
        current(&store, b"user.email"),
        current(&store, b"user.email")
    );
    assert_eq!(1, fixture.row_count());
}

#[test]
fn testTheCurrentKeyOfAScopeIsResolvedOncePerProcess() {
    let fixture = setup();
    let store = fixture.default_store();
    let reference = current(&store, b"user.email");
    fixture.delete_all();

    assert_eq!(reference, current(&store, b"user.email"));
}

#[test]
fn testForgettingSendsTheNextResolutionBackToTheDatabase() {
    let fixture = setup();
    let store = fixture.default_store();
    let reference = current(&store, b"user.email");
    store.forget();
    fixture.delete_all();

    assert_ne!(reference, current(&store, b"user.email"));
}

#[test]
fn testARememberedKeyIsStillDroppedOnceItsAgeIsReached() {
    let store = setup().store(Arguments::max_age(Some(0)));

    assert_ne!(
        current(&store, b"user.email"),
        current(&store, b"user.email")
    );
}

#[test]
fn testEachScopeGetsItsOwnRow() {
    let fixture = setup();
    let store = fixture.default_store();
    store.current(b"user.email").unwrap();
    store.current(b"user.phone").unwrap();

    assert_eq!(2, fixture.row_count());
}

#[test]
fn testTheNewestRowOfAScopeIsTheCurrentOne() {
    let fixture = setup();
    let store = fixture.default_store();
    let retired = current(&store, b"user.email");
    let fresh = store.rotate(b"user.email").unwrap().reference.clone();
    store.forget();

    assert_eq!(fresh, current(&store, b"user.email"));
    // without the retired row its payloads would become unreadable
    assert_eq!(2, fixture.row_count());
    assert_ne!(retired, fresh);
}

#[test]
fn testAPayloadWrittenBeforeARotationStillDecrypts() {
    let (store, encrypter) = with_encrypter(setup().default_store());
    let envelope = encrypter
        .encrypt(b"user.email", b"written before", b"")
        .unwrap();
    store.rotate(b"user.email").unwrap();
    store.forget();

    assert_eq!(
        b"written before",
        &encrypter.decrypt(&envelope, b"").unwrap()[..]
    );
}

#[test]
fn testAKeyMintedInARolledBackTransactionIsNotEncryptedWith() {
    let fixture = setup();
    let (store, encrypter) = with_encrypter(fixture.default_store());
    run(fixture.connection.begin_transaction());
    store.current(b"user.email").unwrap();
    run(fixture.connection.roll_back());

    let envelope = encrypter
        .encrypt(b"user.email", b"after the rollback", b"")
        .unwrap();
    store.forget();

    assert_eq!(
        b"after the rollback",
        &encrypter.decrypt(&envelope, b"").unwrap()[..]
    );
    assert_eq!(1, fixture.row_count());
}

#[test]
fn testAKeyMintedInARolledBackSavepointIsNotEncryptedWith() {
    let fixture = setup();
    let (store, encrypter) = with_encrypter(fixture.default_store());
    run(fixture.connection.begin_transaction());
    run(fixture.connection.begin_transaction());
    store.current(b"user.email").unwrap();
    run(fixture.connection.roll_back());

    let envelope = encrypter
        .encrypt(b"user.email", b"after the savepoint", b"")
        .unwrap();
    run(fixture.connection.commit());
    store.forget();

    assert_eq!(
        b"after the savepoint",
        &encrypter.decrypt(&envelope, b"").unwrap()[..]
    );
    assert_eq!(1, fixture.row_count());
}

#[test]
fn testAKeyMintedInATransactionIsTrustedOnceItsCommitWasSeen() {
    let (fixture, queries) = recording();
    let store = fixture.default_store();
    run(fixture.connection.begin_transaction());
    store.current(b"user.email").unwrap();
    store.current(b"user.email").unwrap();
    run(fixture.connection.commit());

    taken(&queries);
    store.current(b"user.email").unwrap();
    let lookups = taken(&queries);
    assert_eq!(1, lookups.len(), "{lookups:?}");
    assert!(lookups[0].starts_with("SELECT 1 FROM"));

    store.current(b"user.email").unwrap();
    store.current(b"user.email").unwrap();
    // a key seen committed is not looked up again
    assert_eq!(Vec::<String>::new(), taken(&queries));
}

#[test]
fn testAReferenceIsResolvedOncePerProcess() {
    let (fixture, queries) = recording();
    let store = fixture.default_store();
    let reference = current(&store, b"user.email");
    store.forget();

    taken(&queries);
    store.get(reference.as_bytes()).unwrap();
    assert_eq!(1, taken(&queries).len());

    store.get(reference.as_bytes()).unwrap();
    store.get(reference.as_bytes()).unwrap();
    assert_eq!(Vec::<String>::new(), taken(&queries));
}

#[test]
fn testTheKeyHeldForAScopeIsHandedBackByReferenceWithoutAQuery() {
    let (fixture, queries) = recording();
    let store = fixture.default_store();
    let reference = current(&store, b"user.email");

    taken(&queries);
    assert_eq!(
        plaintext_of(&store.current(b"user.email").unwrap()),
        plaintext_of(&store.get(reference.as_bytes()).unwrap())
    );
    assert_eq!(Vec::<String>::new(), taken(&queries));
}

#[test]
fn testOpeningSeventeenValuesSealedUnderOneScopeReadsItsRowOnce() {
    let (fixture, queries) = recording();
    let (store, encrypter) = with_encrypter(fixture.default_store());
    let sealed: Vec<_> = (0..17)
        .map(|i| {
            let value = format!("value {i}");
            let envelope = encrypter.encrypt(b"user", value.as_bytes(), b"").unwrap();
            (value, envelope)
        })
        .collect();
    store.forget();

    taken(&queries);
    for (value, envelope) in &sealed {
        assert_eq!(
            value.as_bytes(),
            &encrypter.decrypt(envelope, b"").unwrap()[..]
        );
    }
    assert_eq!(1, taken(&queries).len());
}

#[test]
fn testAReferenceDestroyedUnderneathTheProcessIsOpenedUntilItIsForgotten() {
    let fixture = setup();
    let store = fixture.default_store();
    let reference = current(&store, b"user.email");
    let plaintext = plaintext_of(&store.get(reference.as_bytes()).unwrap());
    fixture.delete_all();

    assert_eq!(
        plaintext,
        plaintext_of(&store.get(reference.as_bytes()).unwrap())
    );

    store.forget();
    assert_throws(DATA_KEY_NOT_FOUND, store.get(reference.as_bytes()));
}

#[test]
fn testAKeyMintedInARolledBackTransactionIsNotOpenedByReferenceEither() {
    let fixture = setup();
    let store = fixture.default_store();
    run(fixture.connection.begin_transaction());
    let reference = current(&store, b"user.email");
    store.get(reference.as_bytes()).unwrap();
    run(fixture.connection.roll_back());

    assert_throws(DATA_KEY_NOT_FOUND, store.get(reference.as_bytes()));
}

#[test]
fn testAZeroMaxAgeRotatesOnEveryCall() {
    let fixture = setup();
    let store = fixture.store(Arguments::max_age(Some(0)));

    assert_ne!(
        current(&store, b"user.email"),
        current(&store, b"user.email")
    );
    assert_eq!(2, fixture.row_count());
}

#[test]
fn testAnUnreachedMaxAgeDoesNotRotate() {
    let fixture = setup();
    let store = fixture.store(Arguments::max_age(Some(3600)));

    assert_eq!(
        current(&store, b"user.email"),
        current(&store, b"user.email")
    );
    assert_eq!(1, fixture.row_count());
}

#[test]
fn testAStoreThatWasToldNothingRetiresAKeyOlderThanTheDefaultAge() {
    let fixture = setup();
    let store = fixture.default_store();
    let aged = fixture.age(
        &store,
        b"user.email",
        DataKeyStore::DEFAULT_MAX_AGE_SECONDS + 86400,
    );
    store.forget();

    assert_ne!(aged, current(&store, b"user.email"));
    assert_eq!(2, fixture.row_count());
}

#[test]
fn testAKeyYoungerThanTheDefaultAgeIsKept() {
    let fixture = setup();
    let store = fixture.default_store();
    let kept = fixture.age(
        &store,
        b"user.email",
        DataKeyStore::DEFAULT_MAX_AGE_SECONDS - 86400,
    );
    store.forget();

    assert_eq!(kept, current(&store, b"user.email"));
    assert_eq!(1, fixture.row_count());
}

#[test]
fn testANullMaxAgeNeverRotates() {
    let fixture = setup();
    let store = fixture.store(Arguments::max_age(None));
    let kept = fixture.age(
        &store,
        b"user.email",
        10 * DataKeyStore::DEFAULT_MAX_AGE_SECONDS,
    );
    store.forget();

    assert_eq!(kept, current(&store, b"user.email"));
    assert_eq!(1, fixture.row_count());
}

/// `new MockClock('2020-01-01 00:00:00')`.
fn mock_clock() -> Arc<MockClock> {
    Arc::new(MockClock::new("2020-01-01 00:00:00", None).unwrap())
}

fn with_clock(clock: &Arc<MockClock>, max_age_seconds: Option<i64>) -> Arguments {
    let clock: Arc<dyn PsrClockInterface> = clock.clone();
    Arguments::options(DataKeyStoreOptions {
        clock: Some(clock),
        max_age_seconds,
        ..Default::default()
    })
}

const DEFAULT_AGE: Option<i64> = Some(DataKeyStore::DEFAULT_MAX_AGE_SECONDS);

#[test]
fn testTheClockDatesTheReference() {
    let clock = mock_clock();
    let store = setup().store(with_clock(&clock, DEFAULT_AGE));

    let reference = current(&store, b"user.email");
    let created = uuid_of(&reference).get_date_time().unwrap().unwrap();
    assert_eq!(clock.now().get_timestamp(), created.get_timestamp());
}

#[test]
fn testTheClockTellsWhenAKeyRetires() {
    let fixture = setup();
    let clock = mock_clock();
    let store = fixture.store(with_clock(&clock, Some(3600)));
    let first = current(&store, b"user.email");

    clock.sleep(3599_i64).unwrap();
    assert_eq!(first, current(&store, b"user.email"));

    clock.sleep(1_i64).unwrap();
    let second = current(&store, b"user.email");
    // the remembered key retires on the time of the clock
    assert_ne!(first, second);

    clock.sleep(3600_i64).unwrap();
    store.forget();
    // and so does the stored key
    assert_ne!(second, current(&store, b"user.email"));
    assert_eq!(3, fixture.row_count());
}

#[test]
fn testKeysMintedAtTheSameInstantKeepTheirOrder() {
    let store = setup().store(with_clock(&mock_clock(), DEFAULT_AGE));
    let references = vec![
        current(&store, b"user.email"),
        store.rotate(b"user.email").unwrap().reference.clone(),
        store.rotate(b"user.email").unwrap().reference.clone(),
    ];
    store.forget();

    assert_eq!(references[2], current(&store, b"user.email"));
    assert_eq!(references, references_of(&store));
}

fn references_of(store: &DataKeyStore) -> Vec<PhpString> {
    let rows = store.all(None).unwrap();
    rows.into_iter().map(|row| row.reference).collect()
}

#[test]
fn testTheNewestRowStaysTheCurrentOneWhenTheClockGoesBackwards() {
    #[expect(clippy::cast_precision_loss, reason = "a time of now")]
    let now = clock::time() as f64 + 0.1239;
    let store = {
        let _clock = clock::mock_at(now);
        let store = setup().default_store();
        store.current(b"user.email").unwrap();
        store
    };

    // the clock goes back by 800 microseconds, without leaving the millisecond
    let _clock = clock::mock_at(now - 0.0008);
    let fresh = store.rotate(b"user.email").unwrap().reference.clone();
    store.forget();

    assert_eq!(fresh, current(&store, b"user.email"));
}

#[test]
fn testAnUnknownReferenceIsReportedAsSuch() {
    let store = setup().default_store();

    assert_throws(DATA_KEY_NOT_FOUND, store.get(&[0; 16]));
}

#[test]
fn testAllListsOldestFirstAndFiltersByClient() {
    let store = setup().default_store();
    let references = vec![current(&store, b"a"), current(&store, b"b")];

    assert_eq!(references, references_of(&store));
    assert_eq!(2, store.all(Some(b"default")).unwrap().len());
    assert_eq!(0, store.all(Some(b"azure")).unwrap().len());
}

#[test]
fn testRewrapOnAnUnknownReferenceThrows() {
    let store = setup().default_store();
    let plaintext = plaintext_of(&store.current(b"user.email").unwrap());
    let row = only_row(&store);
    let unknown = [0; 16];
    let binding = StoredDataKey::binding_for(&unknown, row.scope.as_bytes(), &plaintext, SECRET);

    assert_throws(
        DATA_KEY_NOT_FOUND,
        store.rewrap(
            &StoredDataKey::new(
                &unknown[..],
                row.scope,
                row.wrapped.clone(),
                row.client,
                binding,
            ),
            &DataKey::new(plaintext, row.wrapped),
            b"default",
            false,
        ),
    );
}

/// `new DataKey($key, $kms->encrypt('app', $key))`.
fn wrapped_by(kms: &InMemoryKms, key: &[u8]) -> DataKey {
    DataKey::new(key, kms.encrypt(b"app", key, b"").unwrap())
}

#[test]
fn testARowEditedSinceItWasListedIsNotRewrapped() {
    let fixture = setup();
    let kms = Arc::new(InMemoryKms::new().unwrap());
    let store = fixture.store(Arguments::client(&kms));
    let plaintext = plaintext_of(&store.current(b"user.email").unwrap());
    let row = only_row(&store);
    fixture.execute(
        &format!("UPDATE {TABLE} SET scope = ?"),
        &[(b"user.phone", STRING)],
    );

    assert_throws(
        DATA_KEY_NOT_FOUND,
        store.rewrap(&row, &wrapped_by(&kms, &plaintext), b"default", false),
    );
}

#[rstest]
fn testRewrappingAKeyThatDoesNotMatchItsRowIsRefused(
    #[values(false, true)] accept_v1_binding: bool,
) {
    let fixture = setup();
    let kms = Arc::new(InMemoryKms::new().unwrap());
    let store = fixture.store(Arguments::client(&kms));
    store.current(b"user.email").unwrap();
    let before = fixture.row();

    assert_throws(
        DECRYPTION_FAILED,
        store.rewrap(
            &only_row(&store),
            &wrapped_by(&kms, &[b'A'; 32]),
            b"default",
            accept_v1_binding,
        ),
    );

    assert_eq!(before, fixture.row());
}

#[test]
fn testRewrappingBindsTheKeyAgainUnderTheFirstSecret() {
    let fixture = setup();
    let kms = Arc::new(InMemoryKms::new().unwrap());
    let handle = fixture
        .store(Arguments::client(&kms).secrets(&["old"]))
        .current(b"user.email")
        .unwrap();
    let plaintext = plaintext_of(&handle);

    let store = fixture.reopen(Arguments::client(&kms).secrets(&["new", "old"]));
    store
        .rewrap(
            &only_row(&store),
            &wrapped_by(&kms, &plaintext),
            b"default",
            false,
        )
        .unwrap();

    let store = fixture.reopen(Arguments::client(&kms).secrets(&["new"]));
    assert_eq!(
        plaintext,
        plaintext_of(&store.get(handle.reference.as_bytes()).unwrap())
    );
}

#[test]
fn testAKeyBoundUnderAPreviousSecretIsStillRead() {
    let fixture = setup();
    let kms = Arc::new(InMemoryKms::new().unwrap());
    let handle = fixture
        .store(Arguments::client(&kms).secrets(&["old"]))
        .current(b"user.email")
        .unwrap();
    let get = |secrets: &[&'static str]| {
        fixture
            .reopen(Arguments::client(&kms).secrets(secrets))
            .get(handle.reference.as_bytes())
    };

    assert_eq!(
        plaintext_of(&handle),
        plaintext_of(&get(&["new", "old"]).unwrap())
    );
    assert_throws(DECRYPTION_FAILED, get(&["new"]));
}

#[test]
fn testANewKeyIsBoundUnderTheFirstSecret() {
    let fixture = setup();
    let kms = Arc::new(InMemoryKms::new().unwrap());
    let handle = fixture
        .store(Arguments::client(&kms).secrets(&["new", "old"]))
        .current(b"user.email")
        .unwrap();

    let store = fixture.reopen(Arguments::client(&kms).secrets(&["new"]));
    assert_eq!(
        plaintext_of(&handle),
        plaintext_of(&store.get(handle.reference.as_bytes()).unwrap())
    );
}

#[test]
fn testAKeyBoundBy820IsRefused() {
    let fixture = setup();
    let store = fixture.default_store();
    let handle = store.current(b"user.email").unwrap();
    let reference = fixture.bind_as_v1(&handle, b"user.email", SECRET);
    store.forget();

    assert_throws(DECRYPTION_FAILED, store.current(b"user.email"));
    assert_throws(DECRYPTION_FAILED, store.get(reference.as_bytes()));
}

#[test]
fn testRewrappingAKeyBoundBy820IsRefusedUnlessAccepted() {
    let fixture = setup();
    let kms = Arc::new(InMemoryKms::new().unwrap());
    let store = fixture.store(Arguments::client(&kms));
    let handle = store.current(b"user.email").unwrap();
    let plaintext = plaintext_of(&handle);
    fixture.bind_as_v1(&handle, b"user.email", SECRET);
    let before = fixture.row();

    assert_throws(
        DECRYPTION_FAILED,
        store.rewrap(
            &only_row(&store),
            &wrapped_by(&kms, &plaintext),
            b"default",
            false,
        ),
    );

    assert_eq!(before, fixture.row());
}

#[test]
fn testRewrappingAKeyBoundBy820BindsItAgainUnderTheFirstSecret() {
    let fixture = setup();
    let kms = Arc::new(InMemoryKms::new().unwrap());
    let handle = fixture
        .store(Arguments::client(&kms).secrets(&["old"]))
        .current(b"user.email")
        .unwrap();
    let plaintext = plaintext_of(&handle);
    fixture.bind_as_v1(&handle, b"user.email", b"old");

    let store = fixture.reopen(Arguments::client(&kms).secrets(&["new", "old"]));
    store
        .rewrap(
            &only_row(&store),
            &wrapped_by(&kms, &plaintext),
            b"default",
            true,
        )
        .unwrap();

    let store = fixture.reopen(Arguments::client(&kms).secrets(&["new"]));
    assert_eq!(
        plaintext,
        plaintext_of(&store.get(handle.reference.as_bytes()).unwrap())
    );
}

#[rstest]
#[case(&[""])]
#[case(&[])]
#[case(&["secret", ""])]
fn testAStoreNeedsANonEmptySecret(#[case] secrets: &[&'static str]) {
    assert_throws(
        INVALID_ARGUMENT,
        setup().try_reopen(Arguments::default().secrets(secrets)),
    );
}

#[test]
fn testAKeyWrappedUnderAMasterKeyOfTheAttackerIsRefused() {
    let fixture = setup();
    let attacker_key = random_key();
    let kms = open_ssl_kms([
        ("app", random_key()),
        ("shared-by-the-attacker", attacker_key.clone()),
    ]);
    let store = fixture.store(Arguments::client(&Arc::new(kms)));
    store.current(b"user.email").unwrap();
    store.forget();

    let planted = [b'A'; 32];
    let wrapped = open_ssl_kms([("shared-by-the-attacker", attacker_key)])
        .encrypt(b"shared-by-the-attacker", &planted, b"")
        .unwrap();
    let reference = fixture.plant(b"user.email", wrapped, &planted);

    assert_throws(DECRYPTION_FAILED, store.current(b"user.email"));
    assert_throws(DECRYPTION_FAILED, store.get(reference.as_bytes()));
}

#[test]
fn testAKeyWrappedUnderThePublicKeyOfASealedBoxIsRefused() {
    let fixture = setup();
    let keypair = box_keypair();
    let sealed_box =
        |key: &[u8]| SealedBoxKms::new(Arc::new(InMemoryKeyLoader::new([("app", key)])));
    let store = fixture.store(Arguments::client(&Arc::new(sealed_box(&keypair))));
    store.current(b"user.email").unwrap();
    store.forget();

    let planted = [b'A'; 32];
    // sodium_crypto_box_seal() with the public key only
    let wrapped = sealed_box(&keypair[32..])
        .encrypt(b"app", &planted, b"")
        .unwrap();
    fixture.plant(b"user.email", wrapped, &planted);

    assert_throws(DECRYPTION_FAILED, store.current(b"user.email"));
}

#[test]
fn testAProviderMigrationTouchesTheKeysAndNotThePayloads() {
    let aws = Arc::new(open_ssl_kms([("app", random_key())]));
    let azure = Arc::new(open_ssl_kms([("app", random_key())]));
    let (store, encrypter) = with_encrypter(setup().store(Arguments {
        clients: vec![("aws", aws.clone()), ("azure", azure.clone())],
        client: "aws",
        ..Default::default()
    }));

    let envelope = encrypter
        .encrypt(b"user.email", b"survives the migration", b"")
        .unwrap();
    let frozen = envelope.to_bytes();

    for row in store.all(Some(b"aws")).unwrap() {
        let plaintext = aws.decrypt(&row.wrapped, b"").unwrap();
        let wrapped = azure.encrypt(b"app", &plaintext, b"").unwrap();
        store
            .rewrap(&row, &DataKey::new(plaintext, wrapped), b"azure", false)
            .unwrap();
    }
    store.forget();

    assert_eq!(
        b"survives the migration",
        &encrypter.decrypt(&envelope, b"").unwrap()[..]
    );
    // the payload itself is never rewritten
    assert_eq!(frozen, envelope.to_bytes());
    assert_eq!(1, store.all(Some(b"azure")).unwrap().len());
    assert_eq!(0, store.all(Some(b"aws")).unwrap().len());
}

#[test]
fn testARowClaimingTheWrongClientFailsToUnwrap() {
    let store = setup().store(Arguments {
        clients: vec![
            ("aws", Arc::new(open_ssl_kms([("app", random_key())]))),
            ("azure", Arc::new(open_ssl_kms([("app", random_key())]))),
        ],
        client: "aws",
        ..Default::default()
    });
    let handle = store.current(b"user.email").unwrap();
    let row = only_row(&store);
    let data_key = DataKey::new(plaintext_of(&handle), row.wrapped.clone());
    store.rewrap(&row, &data_key, b"azure", false).unwrap();
    store.forget();

    assert_throws(DECRYPTION_FAILED, store.get(handle.reference.as_bytes()));
}

#[test]
fn testARowCopiedUnderAFreshReferenceNoLongerUnwraps() {
    let fixture = setup();
    let store = fixture.default_store();
    store.current(b"user.email").unwrap();
    let mut row = only_row(&store);
    let uuid = Uuid::generate_v7(None).unwrap();
    let uuid = Uuid::from_rfc4122(Static::Class(UuidClass::V7), uuid.as_bytes()).unwrap();
    row.reference = PhpString::from(uuid.to_binary());
    fixture.insert(&row);
    store.forget();

    assert_throws(DECRYPTION_FAILED, store.current(b"user.email"));
}

#[test]
fn testAKeyMovedToAnotherScopeNoLongerUnwraps() {
    let fixture = setup();
    let store = fixture.default_store();
    let reference = current(&store, b"user.email");
    store.forget();
    fixture.move_to_phone(&reference);

    assert_throws(DECRYPTION_FAILED, store.get(reference.as_bytes()));
}

#[test]
fn testAMissingClientIsReportedLoudly() {
    let store = setup().store(Arguments {
        client: "typo",
        ..Default::default()
    });

    assert_throws_message(
        LOGIC,
        "No KMS client named \"typo\" is registered on the data key store.",
        store.current(b"user.email"),
    );
}

#[test]
fn testRewrappingUnderAnUntrustedClientLeavesTheRowUnchanged() {
    let fixture = setup();
    let store = fixture.default_store();
    let plaintext = plaintext_of(&store.current(b"user.email").unwrap());
    let before = fixture.row();

    assert_throws(
        LOGIC,
        store.rewrap(
            &only_row(&store),
            &DataKey::new(plaintext, Ciphertext::new("untrusted", "app")),
            b"untrusted",
            false,
        ),
    );

    assert_eq!(before, fixture.row());
}

#[test]
fn testACachedKeyCannotBeMovedToAnotherScope() {
    let fixture = setup();
    let store = fixture.default_store();
    let reference = current(&store, b"user.email");
    fixture.move_to_phone(&reference);

    for _ in 0..2 {
        assert_throws(DECRYPTION_FAILED, store.current(b"user.phone"));
    }

    assert_eq!(1, fixture.row_count());
}

#[test]
fn testACachedKeyCannotUseAnUntrustedClientWhenResolvingAScope() {
    let fixture = setup();
    let store = fixture.default_store();
    let reference = current(&store, b"user.email");
    store.forget();
    store.get(reference.as_bytes()).unwrap();
    fixture.execute(
        &format!("UPDATE {TABLE} SET client = ? WHERE id = ?"),
        &[(b"untrusted", STRING), (reference.as_bytes(), BINARY)],
    );

    assert_throws(LOGIC, store.current(b"user.email"));
}

/// `'/'.bin2hex($context).'/'`: how the test KMS shows the context.
fn shown(context: &[u8]) -> String {
    format!("/{}/", String::from_utf8(bin2hex(context)).unwrap())
}

#[test]
fn testAStoreThatWasNotToldToBindAContextWrapsWithNone() {
    let fixture = setup();
    let kms = Arc::new(InMemoryKms::named("aws"));
    fixture
        .store(Arguments::client(&kms))
        .current(b"user.email")
        .unwrap();

    let material = fixture.key_material();
    assert!(material.contains(&shown(b"")), "{material}");
}

#[test]
fn testAContextBindingStoreWrapsItsKeysUnderTheReferenceAndTheScope() {
    let fixture = setup();
    let reference = current(&fixture.store(Arguments::binding()), b"user.email");

    let context = StoredDataKey::wrapping_context_for(reference.as_bytes(), b"user.email");
    let material = fixture.key_material();
    assert!(material.contains(&shown(context.as_bytes())), "{material}");
}

#[test]
fn testAContextBindingStoreUnwrapsUnderTheSameContext() {
    let store = setup().store(Arguments::binding());
    let handle = store.current(b"user.email").unwrap();
    let plaintext = plaintext_of(&handle);
    store.forget();

    assert_eq!(
        plaintext,
        plaintext_of(&store.get(handle.reference.as_bytes()).unwrap())
    );
}

/// The binding is made again for the scope that the row now states, so that
/// only the backend is left to refuse it.
#[test]
fn testAContextBindingStoreIsRefusedAKeyWrappedForAnotherScope() {
    let fixture = setup();
    let store = fixture.store(Arguments::binding());
    let handle = store.current(b"user.email").unwrap();
    let reference = handle.reference.as_bytes();
    let binding = binding_of(&handle, reference, b"user.phone");
    store.forget();
    fixture.execute(
        &format!("UPDATE {TABLE} SET scope = ?, binding = ? WHERE id = ?"),
        &[
            (b"user.phone", STRING),
            (binding.as_bytes(), BINARY),
            (reference, BINARY),
        ],
    );

    assert_throws(DECRYPTION_FAILED, store.get(reference));
}

#[test]
fn testTheContextAStoreWrapsWithIsWhatItStates() {
    let fixture = setup();
    let bound = fixture.store(Arguments::binding());
    let reference = current(&bound, b"user.email");
    let row = only_row(&bound);

    assert_eq!(
        StoredDataKey::wrapping_context_for(reference.as_bytes(), b"user.email"),
        bound.wrapping_context_of(&row)
    );
    // a store that binds nothing says so
    assert_eq!(
        PhpString::default(),
        fixture
            .reopen(Arguments::default())
            .wrapping_context_of(&row)
    );
}

#[test]
fn testARowWrittenBeforeTheContextIsMovedOverByAnUnboundRewrap() {
    let fixture = setup();
    let kms = Arc::new(InMemoryKms::named("aws"));
    let unbound = fixture.store(Arguments::client(&kms));
    let plaintext = plaintext_of(&unbound.current(b"user.email").unwrap());

    let mut arguments = Arguments::client(&kms);
    arguments.options.bind_wrapping_context = true;
    let bound = fixture.reopen(arguments);
    let row = only_row(&bound);
    let context = bound.wrapping_context_of(&row);

    let rewrapped = kms
        .unwrap_data_key(&row.wrapped, b"")
        .unwrap()
        .use_key(|dek| {
            let wrapped = kms.encrypt(b"app", dek, context.as_bytes())?;
            Ok(DataKey::new(dek, wrapped))
        })
        .unwrap();
    bound.rewrap(&row, &rewrapped, b"default", false).unwrap();

    assert_eq!(
        plaintext,
        plaintext_of(&bound.get(row.reference.as_bytes()).unwrap())
    );
}

/// The options with the table `app_deks`.
fn custom_table() -> Arguments {
    Arguments::options(DataKeyStoreOptions {
        table: "app_deks".to_owned(),
        ..Default::default()
    })
}

#[test]
fn testACustomTableNameIsHonoured() {
    let fixture = setup();
    fixture
        .store(custom_table())
        .current(b"user.email")
        .unwrap();

    let schema_manager = run(fixture.connection.create_schema_manager());
    assert!(run(schema_manager.tables_exist(&["app_deks"])));
}

/// `$store->configureSchema($schema, static fn (): bool => $same)`.
fn configured(arguments: Arguments, schema: Schema, same: bool) -> Schema {
    setup()
        .reopen(arguments)
        .configure_schema(schema, &mut |_| Ok(same))
        .unwrap()
}

/// `new Schema()`.
fn empty_schema() -> Schema {
    Schema::editor().create().unwrap()
}

#[test]
fn testConfigureSchemaDescribesTheSixColumnsTheQueriesName() {
    let schema = configured(Arguments::default(), empty_schema(), true);
    let table = schema.get_table(TABLE).unwrap();

    for (name, ty, length) in [
        ("id", Types::BINARY, Some(16)),
        ("scope", Types::STRING, Some(191)),
        ("key_material", Types::BLOB, None),
        ("master_key_id", Types::STRING, Some(255)),
        ("client", Types::STRING, Some(64)),
        ("binding", Types::BINARY, Some(32)),
    ] {
        let column = table.get_column(name).unwrap();
        assert_eq!(
            (ty, length),
            (column.get_type_name(), column.get_length()),
            "{name}"
        );
    }
    assert_eq!(6, table.get_columns().len());
}

#[test]
fn testConfigureSchemaKeysTheTableOnItsReferenceAndIndexesTheScopeLookup() {
    let schema = configured(Arguments::default(), empty_schema(), true);
    let connection = connect(None);
    let platform = run(connection.get_database_platform());
    let sql = schema.to_sql(platform).unwrap().join("\n");

    let id = schema.get_table(TABLE).unwrap().get_column("id").unwrap();
    assert!(id.get_fixed());
    assert!(sql.contains("PRIMARY KEY (id)"), "{sql}");
    let index = format!("CREATE INDEX {TABLE}_scope_idx ON {TABLE} (scope, id)");
    assert!(sql.contains(&index), "{sql}");
}

#[test]
fn testConfigureSchemaHonoursACustomTableName() {
    let schema = configured(custom_table(), empty_schema(), true);

    assert!(schema.has_table("app_deks"));
    assert!(!schema.has_table(TABLE));
}

#[test]
fn testConfigureSchemaLeavesAnotherDatabaseAlone() {
    let schema = configured(Arguments::default(), empty_schema(), false);

    assert!(!schema.has_table(TABLE));
}

#[test]
fn testConfigureSchemaDoesNotOverwriteATableTheApplicationAlreadyDeclared() {
    let table = Table::new(TABLE).unwrap();
    let schema = empty_schema().edit().add_table(table).create().unwrap();
    let schema = configured(Arguments::default(), schema, true);

    assert_eq!(0, schema.get_table(TABLE).unwrap().get_columns().len());
}

/// What the caller of `configureSchema()` throws goes to its caller.
#[test]
fn an_error_of_the_database_check_is_given() {
    let store = setup().reopen(Arguments::default());
    let result = store.configure_schema(empty_schema(), &mut |execute| {
        assert_throws(
            "Doctrine\\DBAL\\Exception\\SyntaxErrorException",
            execute("NO SQL"),
        );
        Err(Thrown::new("Exception", "no check", 0))
    });

    assert_eq!("no check", result.unwrap_err().message.to_string_lossy());
}
