//! Port of `AutomaticEncryptedColumnTest`: encrypted columns without a key.
//!
//! PHP gives a live connection another type provider. Here the provider
//! belongs to the connection, so these tests read the database file through
//! a second connection.
//!
//! Upstream: symfony/doctrine-orm-key-management Tests/AutomaticEncryptedColumnTest.php

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, MutexGuard};

use php2rs_compatibility_tools::hash::{Output, hash};
use php2rs_compatibility_tools::value::{Object, PhpString, Thrown, Value, php_array, serialize};
use php2rs_rustfony_doctrine_orm_key_management::dependency_injection::ConfigureEncryptedColumns;
use php2rs_rustfony_doctrine_orm_key_management::event_listener::EncryptedColumnListener;
use php2rust_doctrine_dbal::platforms::AbstractPlatform;
use php2rust_doctrine_dbal::types::{
    ConversionError, StringType, Type, TypeProvider, TypeRegistry,
};
use php2rust_doctrine_dbal::{Configuration as DbalConfiguration, Connection, DriverManager};
use php2rust_doctrine_event_manager::{
    EventArgs, EventListener, EventListenerRegistry as _, EventManager, ListenerError,
};
use php2rust_doctrine_orm::cache::pool::{ArrayAdapter, CacheItemPool};
use php2rust_doctrine_orm::configuration::Configuration;
use php2rust_doctrine_orm::entity_manager::EntityManager;
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::event::LoadClassMetadataEventArgs;
use php2rust_doctrine_orm::events;
use php2rust_doctrine_orm::mapping::driver::AttributeDriver;
use php2rust_doctrine_orm::mapping::naming_strategy::{
    DefaultNamingStrategy, NamingStrategy, UnderscoreNamingStrategy,
};
use php2rust_doctrine_orm::run_now::run_now;
use php2rust_doctrine_persistence::mapping::ClassMetadata as PersistenceClassMetadata;
use php2rust_doctrine_persistence::mapping::driver::MappingDriver;
use rstest::rstest;
use symfony_cache::adapter::SharedAdapter;
use symfony_cache::array_adapter::ArrayAdapter as SymfonyArrayAdapter;
use symfony_doctrine_dbal_key_management::EncryptedType;
use symfony_key_management::exception::DECRYPTION_FAILED;
use symfony_key_management::test::{InMemoryDataKeyStore, InMemoryDataKeyStoreOptions};
use symfony_key_management::{Envelope, EnvelopeCrypter, StoredEnvelopeEncrypter};

use crate::support::{
    self, assert_text, assert_throws, column, create_schema, entity, execute, fetch_associative,
    fetch_one, find, fixture, get, get_object, metadata, save, set, try_find,
};

const AUTOMATIC: &str = "Automatic\\AutomaticRecord";
const MUTATED: &str = "Automatic\\MutatedRecord";

type Manager = Arc<dyn EntityManagerInterface>;
type OrmCache = Arc<dyn CacheItemPool>;

/// A database file that goes away with the test.
struct Database(PathBuf);

impl Database {
    fn new() -> Self {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let name = format!("sf_key_management_{}_{number}.db", std::process::id());
        Self(std::env::temp_dir().join(name))
    }

    /// A connection with a new type registry.
    fn connection(&self) -> Arc<Connection> {
        let mut dbal = DbalConfiguration::new();
        dbal.set_type_provider(Arc::new(TypeRegistry::new()));
        let path = self.0.to_str().unwrap();
        let parameters = php_array!["driver" => "pdo_sqlite", "path" => path];
        Arc::new(DriverManager::get_connection(parameters, Some(dbal)).unwrap())
    }
}

impl Drop for Database {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

struct Setup {
    connection: Arc<Connection>,
    store: Arc<InMemoryDataKeyStore>,
    /// The turn on the global type registry.
    _turn: Option<MutexGuard<'static, ()>>,
}

/// The options of `manager()`.
#[derive(Default)]
struct Options {
    cache: Option<OrmCache>,
    strategy: Option<Arc<dyn NamingStrategy>>,
    listener: Option<EncryptedColumnListener>,
    cache_only: bool,
}

impl Setup {
    /// `setUp()`: the connection uses the global type registry.
    fn new() -> Self {
        let turn = support::global_types();
        Self {
            _turn: Some(turn),
            ..Self::with(support::connection(DbalConfiguration::new()))
        }
    }

    fn with(connection: Arc<Connection>) -> Self {
        let store = InMemoryDataKeyStore::new(InMemoryDataKeyStoreOptions::default());
        Self {
            connection,
            store: Arc::new(store.unwrap()),
            _turn: None,
        }
    }

    fn envelopes(&self) -> Arc<dyn EnvelopeCrypter> {
        let store = Arc::clone(&self.store);
        Arc::new(StoredEnvelopeEncrypter::new(store, None))
    }

    fn listener(&self, cache: Option<SharedAdapter>) -> EncryptedColumnListener {
        EncryptedColumnListener::new(php_array![], Some(self.envelopes()), cache)
    }

    /// `manager($classes)`.
    fn manager(&self, classes: &[&str]) -> Manager {
        self.manager_with(classes, Options::default()).unwrap()
    }

    fn manager_with(&self, classes: &[&str], options: Options) -> Result<Manager, Thrown> {
        let configuration = configuration(classes, &options);
        let listener = Arc::new(options.listener.unwrap_or_else(|| self.listener(None)));
        let manager = self.entity_manager(configuration, vec![Arc::clone(&listener) as Arc<_>]);
        listener.register(&manager, "default")?;
        Ok(manager)
    }

    /// `new EntityManager($connection, $configuration, $events)`.
    fn entity_manager(
        &self,
        configuration: Configuration,
        listeners: Vec<Arc<dyn EventListener>>,
    ) -> Manager {
        let events = EventManager::new();
        for listener in listeners {
            events.add_event_listener(&[events::LOAD_CLASS_METADATA], listener);
        }
        let connection = Arc::clone(&self.connection);
        EntityManager::create(connection, configuration, Some(Arc::new(events))).unwrap()
    }

    /// `renamingManager($metadataCache, $typesCache, $renamesFirst)`.
    fn renaming_manager(
        &self,
        metadata_cache: &OrmCache,
        types_cache: &SharedAdapter,
        renames_first: bool,
    ) -> Manager {
        let listener = Arc::new(self.listener(Some(types_cache.clone())));
        let mut listeners: Vec<Arc<dyn EventListener>> =
            vec![Arc::clone(&listener) as Arc<_>, Arc::new(Renamer)];
        if renames_first {
            listeners.reverse();
        }
        let options = Options {
            cache: Some(Arc::clone(metadata_cache)),
            ..Options::default()
        };
        let manager = self.entity_manager(configuration(&[AUTOMATIC], &options), listeners);
        listener.register(&manager, "default").unwrap();
        manager
    }

    fn platform(&self) -> &(dyn AbstractPlatform + Send + Sync) {
        support::platform(&self.connection)
    }

    fn types(&self) -> Arc<dyn TypeProvider> {
        self.connection.get_configuration().get_type_provider()
    }

    /// `$registry->has($name) ? $registry->override(..) : $registry->register(..)`.
    fn set_type(&self, name: &str, ty: Arc<dyn Type>) {
        let types = self.types();
        let registry = types.as_type_registry().unwrap();
        if registry.has(name) {
            registry.override_type(name, ty).unwrap();
        } else {
            registry.register(name, ty).unwrap();
        }
    }

    /// `type($manager, $class, $field)`.
    fn type_of(&self, manager: &Manager, short: &str, field: &str) -> Arc<dyn Type> {
        let name = metadata(&**manager, short).read().get_type_of_field(field);
        self.types().get(&name.unwrap()).unwrap()
    }

    fn execute(&self, statement: &str) {
        execute(&self.connection, statement);
    }

    /// `find()` refuses the value that another column wrote.
    #[track_caller]
    fn assert_refused(manager: &Manager, short: &str) {
        assert_throws(DECRYPTION_FAILED, "", try_find(&**manager, short));
    }
}

/// `configuration($classes, $cache, $strategy, $cacheOnly)`.
fn configuration(classes: &[&str], options: &Options) -> Configuration {
    let config = support::configuration();
    config.set_metadata_driver_impl(Arc::new(Driver {
        parent: AttributeDriver::new(Vec::<String>::new(), true).unwrap(),
        classes: classes.iter().map(|short| fixture(short)).collect(),
        cache_only: options.cache_only,
    }));
    if let Some(cache) = &options.cache {
        config.set_metadata_cache(Arc::clone(cache));
    }
    if let Some(strategy) = &options.strategy {
        config.set_naming_strategy(Arc::clone(strategy));
    }
    config
}

/// The attribute driver of the classes of one test.
pub struct Driver {
    pub parent: AttributeDriver,
    pub classes: Vec<String>,
    pub cache_only: bool,
}

impl MappingDriver for Driver {
    fn load_metadata_for_class(
        &self,
        class_name: &str,
        metadata: &dyn PersistenceClassMetadata,
    ) -> Result<(), Thrown> {
        if self.cache_only {
            return Err(Thrown::new(
                "LogicException",
                "The serialized metadata cache was not used.",
                0,
            ));
        }
        self.parent.load_metadata_for_class(class_name, metadata)
    }

    fn get_all_class_names(&self) -> Result<Vec<String>, Thrown> {
        Ok(self.classes.clone())
    }

    fn is_transient(&self, class_name: &str) -> Result<bool, Thrown> {
        self.parent.is_transient(class_name)
    }
}

/// The listener that gives the table and the columns of `AutomaticRecord`
/// other names.
struct Renamer;

impl EventListener for Renamer {
    fn call(&self, _event_name: &str, event_args: &dyn EventArgs) -> Result<(), ListenerError> {
        let event_args: &dyn std::any::Any = event_args;
        let event = event_args
            .downcast_ref::<LoadClassMetadataEventArgs>()
            .unwrap();
        let mut metadata = event.get_class_metadata().write();
        if metadata.get_name() == fixture(AUTOMATIC) {
            metadata.set_primary_table(&php_array!["name" => "mutated_record"]);
            for (field, column) in [("first", "renamed_first"), ("second", "renamed_second")] {
                metadata.set_attribute_override(field, &php_array!["columnName" => column])?;
            }
        }
        Ok(())
    }
}

/// `new ArrayAdapter(0, true)`, for the ORM.
fn orm_cache() -> OrmCache {
    Arc::new(ArrayAdapter::new())
}

/// `new ArrayAdapter(0, true)`, for the types.
fn types_cache() -> SharedAdapter {
    SharedAdapter(Arc::new(SymfonyArrayAdapter::new()))
}

fn underscore() -> Options {
    Options {
        strategy: Some(Arc::new(UnderscoreNamingStrategy::default())),
        ..Options::default()
    }
}

/// An `AutomaticRecord` with its two secrets.
fn record() -> Object {
    let secrets = [("first", "first secret"), ("second", "second secret")];
    entity(AUTOMATIC, &secrets)
}

fn is_envelope(value: &Value) -> bool {
    let bytes = value.to_php_string().unwrap();
    Envelope::from_bytes(bytes.as_bytes()).is_ok()
}

#[test]
fn testAnOmittedKeyEncryptsTheMappedColumn() {
    let setup = Setup::new();
    let manager = setup.manager(&[AUTOMATIC]);
    create_schema(&manager, &[AUTOMATIC]);
    save(&*manager, &[&record()]);
    manager.clear().unwrap();

    let stored = fetch_associative(
        &setup.connection,
        "SELECT first_value, second_value FROM automatic_record",
    );
    assert!(is_envelope(column(&stored, "first_value")));
    assert!(is_envelope(column(&stored, "second_value")));
    let read = find(&*manager, AUTOMATIC);
    assert_text("first secret", &get(&read, "first"));
    assert_text("second secret", &get(&read, "second"));
}

#[test]
fn testValuesCopiedBetweenColumnsAreRefused() {
    let setup = Setup::new();
    let manager = setup.manager(&[AUTOMATIC]);
    create_schema(&manager, &[AUTOMATIC]);
    save(&*manager, &[&record()]);
    manager.clear().unwrap();
    setup.execute("UPDATE automatic_record SET first_value = second_value");

    Setup::assert_refused(&manager, AUTOMATIC);
}

#[test]
fn testRenamingTheEntityAndPropertiesKeepsValuesReadable() {
    const RENAMED: &str = "Automatic\\RenamedRecord";
    let setup = Setup::new();
    let manager = setup.manager(&[AUTOMATIC]);
    create_schema(&manager, &[AUTOMATIC]);
    save(&*manager, &[&record()]);

    setup.store.forget();
    let renamed = find(&*setup.manager(&[RENAMED]), RENAMED);
    assert_text("first secret", &get(&renamed, "renamedFirst"));
    assert_text("second secret", &get(&renamed, "renamedSecond"));
}

#[test]
fn testAnExplicitKeyCanRetainTheExistingAutomaticScope() {
    let setup = Setup::new();
    let manager = setup.manager(&[AUTOMATIC]);
    let metadata = metadata(&*manager, AUTOMATIC);
    create_schema(&manager, &[AUTOMATIC]);
    save(
        &*manager,
        &[&entity(AUTOMATIC, &[("first", "first secret")])],
    );
    setup.store.forget();

    let place = {
        let metadata = metadata.read();
        assert_eq!(metadata.get_schema_name(), None);
        Value::Array(php_array![
            Value::Null,
            metadata.get_table_name().unwrap(),
            metadata.get_column_name("first"),
        ])
    };
    let place = serialize::serialize(&place);
    let digest = hash(b"sha256", place.as_bytes(), Output::Hex).unwrap();
    let encrypted = EncryptedType::new(
        setup.types().get("string").unwrap(),
        setup.envelopes(),
        [b"orm:", digest.as_bytes()].concat(),
        Some(b"string"),
    );
    let encrypted: Arc<dyn Type> = Arc::new(encrypted.unwrap());
    setup.set_type("automatic_test_retained_scope", Arc::clone(&encrypted));
    let written = fetch_one(
        &setup.connection,
        "SELECT first_value FROM automatic_record",
    );

    let read = encrypted.convert_to_php_value(&written, setup.platform());
    assert_text("first secret", &read.unwrap());
}

#[test]
fn testTheSameColumnInAnotherTableRefusesCopiedValues() {
    const OTHER: &str = "Automatic\\OtherRecord";
    let setup = Setup::new();
    let manager = setup.manager(&[AUTOMATIC, OTHER]);
    create_schema(&manager, &[AUTOMATIC, OTHER]);
    let other = entity(OTHER, &[("first", "other secret")]);
    save(&*manager, &[&record(), &other]);
    manager.clear().unwrap();
    setup.execute(
        "UPDATE other_record SET first_value = (SELECT first_value FROM automatic_record)",
    );

    Setup::assert_refused(&manager, OTHER);
}

const NAMED: &str = "Automatic\\NamedRecord";

#[test]
fn testNamingStrategiesAndEmbeddedPrefixesUsePhysicalNames() {
    const PHYSICAL: &str = "Automatic\\PhysicalNamedRecord";
    let setup = Setup::new();
    let manager = setup.manager_with(&[NAMED], underscore()).unwrap();
    create_schema(&manager, &[NAMED]);
    let record = entity(NAMED, &[("privateValue", "private secret")]);
    for (name, secret) in [
        ("delivery", "delivery secret"),
        ("billing", "billing secret"),
    ] {
        let address = get_object(&record, name);
        set(&address, "postalCode", Value::from(secret));
    }
    save(&*manager, &[&record]);

    setup.store.forget();
    let physical = find(&*setup.manager(&[PHYSICAL]), PHYSICAL);
    assert_text("private secret", &get(&physical, "secret"));
    assert_text("delivery secret", &get(&physical, "deliverySecret"));
    assert_text("billing secret", &get(&physical, "billingSecret"));
}

#[test]
fn testValuesCopiedBetweenEmbeddedPrefixesAreRefused() {
    let setup = Setup::new();
    let manager = setup.manager_with(&[NAMED], underscore()).unwrap();
    create_schema(&manager, &[NAMED]);
    let record = entity(NAMED, &[]);
    for (name, secret) in [
        ("delivery", "delivery secret"),
        ("billing", "billing secret"),
    ] {
        let address = get_object(&record, name);
        set(&address, "postalCode", Value::from(secret));
    }
    save(&*manager, &[&record]);
    manager.clear().unwrap();
    setup.execute("UPDATE named_record SET delivery_postal_code = billing_postal_code");

    Setup::assert_refused(&manager, NAMED);
}

#[test]
fn testAMappedSuperclassUsesEachConcreteTable() {
    const FIRST: &str = "Automatic\\InheritedRecord";
    const OTHER: &str = "Automatic\\OtherInheritedRecord";
    let setup = Setup::new();
    let manager = setup.manager(&[FIRST, OTHER]);
    create_schema(&manager, &[FIRST, OTHER]);
    let record = entity(FIRST, &[("inherited", "first secret")]);
    let other = entity(OTHER, &[("inherited", "other secret")]);
    save(&*manager, &[&record, &other]);
    manager.clear().unwrap();
    for (short, secret) in [(FIRST, "first secret"), (OTHER, "other secret")] {
        assert_text(secret, &get(&find(&*manager, short), "inherited"));
    }

    manager.clear().unwrap();
    setup.execute(
        "UPDATE other_inherited_record SET inherited_value = (SELECT inherited_value FROM inherited_record)",
    );
    Setup::assert_refused(&manager, OTHER);
}

#[test]
fn testJoinedInheritanceUsesTheTableStoringEachColumn() {
    const ROOT: &str = "Automatic\\JoinedRecord";
    const CHILD: &str = "Automatic\\JoinedChild";
    let setup = Setup::new();
    let manager = setup.manager(&[ROOT, CHILD]);
    create_schema(&manager, &[ROOT, CHILD]);
    let secrets = [("rootValue", "root secret"), ("childValue", "child secret")];
    save(&*manager, &[&entity(CHILD, &secrets)]);
    manager.clear().unwrap();
    let read = find(&*manager, CHILD);
    for (name, secret) in secrets {
        assert_text(secret, &get(&read, name));
    }

    let stored = fetch_one(&setup.connection, "SELECT root_value FROM joined_record");
    for short in [ROOT, CHILD] {
        let ty = setup.type_of(&manager, short, "rootValue");
        let read = ty.convert_to_php_value(&stored, setup.platform());
        assert_text("root secret", &read.unwrap());
    }
    manager.clear().unwrap();
    setup.execute("UPDATE joined_child SET child_value = (SELECT root_value FROM joined_record)");
    Setup::assert_refused(&manager, CHILD);
}

#[test]
fn testSingleTableInheritanceUsesTheRootTableForChildColumns() {
    const ROOT: &str = "Automatic\\SingleRecord";
    const CHILD: &str = "Automatic\\SingleChild";
    const ALIAS: &str = "Automatic\\SingleRecordAlias";
    let setup = Setup::new();
    let manager = setup.manager(&[ROOT, CHILD]);
    create_schema(&manager, &[ROOT, CHILD]);
    let secrets = [("rootValue", "root secret"), ("childValue", "child secret")];
    save(&*manager, &[&entity(CHILD, &secrets)]);
    manager.clear().unwrap();
    assert_text("child secret", &get(&find(&*manager, CHILD), "childValue"));

    setup.store.forget();
    let alias = find(&*setup.manager(&[ALIAS]), ALIAS);
    assert_text("child secret", &get(&alias, "secret"));
}

/// The table of `DottedTableRecord` is `users.email`.
#[derive(Debug, Default)]
struct DottedStrategy(DefaultNamingStrategy);

impl NamingStrategy for DottedStrategy {
    fn class_to_table_name(&self, class_name: &str) -> String {
        if class_name.ends_with("\\DottedTableRecord") {
            return "users.email".to_owned();
        }
        self.0.class_to_table_name(class_name)
    }

    fn property_to_column_name(&self, property_name: &str, class_name: &str) -> String {
        self.0.property_to_column_name(property_name, class_name)
    }

    fn embedded_field_to_column_name(
        &self,
        property_name: &str,
        embedded_column_name: &str,
        class_name: &str,
        embedded_class_name: &str,
    ) -> String {
        self.0.embedded_field_to_column_name(
            property_name,
            embedded_column_name,
            class_name,
            embedded_class_name,
        )
    }

    fn reference_column_name(&self) -> String {
        self.0.reference_column_name()
    }

    fn join_column_name(&self, property_name: &str, class_name: &str) -> String {
        self.0.join_column_name(property_name, class_name)
    }

    fn join_table_name(
        &self,
        source_entity: &str,
        target_entity: &str,
        property_name: &str,
    ) -> String {
        self.0
            .join_table_name(source_entity, target_entity, property_name)
    }

    fn join_key_column_name(
        &self,
        entity_name: &str,
        referenced_column_name: Option<&str>,
    ) -> String {
        self.0
            .join_key_column_name(entity_name, referenced_column_name)
    }
}

#[rstest]
#[case("DottedColumnRecord", "DottedTableRecord")]
#[case("DottedColumnRecord", "DottedSchemaRecord")]
#[case("DottedTableRecord", "DottedSchemaRecord")]
fn testDotsDoNotMergeSchemaTableAndColumnNames(#[case] first: &str, #[case] second: &str) {
    let setup = Setup::new();
    let [first, second] = [first, second].map(|short| format!("Automatic\\{short}"));
    let options = Options {
        strategy: Some(Arc::new(DottedStrategy::default())),
        ..Options::default()
    };
    let manager = setup.manager_with(&[&first, &second], options).unwrap();
    let platform = setup.platform();

    let secret = Value::from("a secret");
    let stored = setup
        .type_of(&manager, &first, "secret")
        .convert_to_database_value(&secret, platform)
        .unwrap();
    let read = setup
        .type_of(&manager, &second, "secret")
        .convert_to_php_value(&stored, platform);
    match read.unwrap_err() {
        ConversionError::Thrown(e) => assert_throws(DECRYPTION_FAILED, "", Err::<(), _>(e)),
        e => panic!("unexpected {e:?}"),
    }
}

/// A type that must not be used any more.
#[derive(Debug)]
struct StaleType;

impl Type for StaleType {
    fn class(&self) -> &'static str {
        "StaleType"
    }

    fn convert_to_php_value(
        &self,
        _value: &Value,
        _platform: &dyn AbstractPlatform,
    ) -> Result<Value, ConversionError> {
        Err(ConversionError::Thrown(Thrown::new(
            "LogicException",
            "A stale automatic type was reused.",
            0,
        )))
    }

    fn get_sql_declaration(
        &self,
        column: &php2rs_compatibility_tools::value::PhpArray,
        platform: &dyn AbstractPlatform,
    ) -> Result<PhpString, php2rust_doctrine_dbal::Exception> {
        StringType.get_sql_declaration(column, platform)
    }
}

/// The two registries of the tests with a warm cache: the global one, and
/// the one of the connection.
fn registry_setup(connection_registry: bool) -> (Setup, Option<Database>) {
    if connection_registry {
        let database = Database::new();
        (Setup::with(database.connection()), Some(database))
    } else {
        (Setup::new(), None)
    }
}

#[rstest]
#[case::global_registry(false)]
#[case::connection_registry(true)]
fn testAWarmSerializedCacheRegistersTypesInAFreshRegistry(#[case] connection_registry: bool) {
    let (mut setup, database) = registry_setup(connection_registry);
    let cache = orm_cache();
    let options = Options {
        cache: Some(Arc::clone(&cache)),
        ..Options::default()
    };
    let manager = setup.manager_with(&[AUTOMATIC], options).unwrap();
    let written = metadata(&*manager, AUTOMATIC);
    create_schema(&manager, &[AUTOMATIC]);
    save(&*manager, &[&record()]);
    manager.clear().unwrap();

    let types = ["first", "second"].map(|field| written.read().get_type_of_field(field).unwrap());
    if let Some(database) = &database {
        setup.connection = database.connection();
        assert!(!setup.types().has(&types[0]));
    } else {
        for name in &types {
            setup.set_type(name, Arc::new(StaleType));
        }
    }

    setup.store.forget();
    let options = Options {
        cache: Some(cache),
        cache_only: true,
        ..Options::default()
    };
    let reader = setup.manager_with(&[AUTOMATIC], options).unwrap();
    assert!(!Arc::ptr_eq(&written, &metadata(&*reader, AUTOMATIC)));
    let read = find(&*reader, AUTOMATIC);
    assert_text("first secret", &get(&read, "first"));
    assert_text("second secret", &get(&read, "second"));

    reader.clear().unwrap();
    setup.execute("UPDATE automatic_record SET first_value = second_value");
    Setup::assert_refused(&reader, AUTOMATIC);
}

fn loaded(manager: &Manager) -> usize {
    manager.get_metadata_factory().get_loaded_metadata().len()
}

#[rstest]
#[case::global_registry(false)]
#[case::connection_registry(true)]
fn testCachedTypesAreRegisteredWithoutLoadingMetadata(#[case] connection_registry: bool) {
    let (mut setup, database) = registry_setup(connection_registry);
    let metadata_cache = orm_cache();
    let query_cache = orm_cache();
    let types_cache = types_cache();
    let dql = format!("SELECT r.first FROM {} r", fixture(AUTOMATIC));
    let expected = || {
        let row = Value::Array(php_array!["first" => "first secret"]);
        Value::Array(php_array![row])
    };

    let options = |setup: &Setup, cache_only| Options {
        cache: Some(Arc::clone(&metadata_cache)),
        listener: Some(setup.listener(Some(types_cache.clone()))),
        cache_only,
        ..Options::default()
    };
    let manager = setup
        .manager_with(&[AUTOMATIC], options(&setup, false))
        .unwrap();
    manager
        .get_configuration()
        .set_query_cache(Arc::clone(&query_cache));
    create_schema(&manager, &[AUTOMATIC]);
    save(
        &*manager,
        &[&entity(AUTOMATIC, &[("first", "first secret")])],
    );
    let result = run_now(manager.create_query(&dql).get_array_result());
    assert_eq!(result.unwrap(), expected());

    if let Some(database) = &database {
        setup.connection = database.connection();
    } else {
        let ty = metadata(&*manager, AUTOMATIC)
            .read()
            .get_type_of_field("first");
        setup.set_type(&ty.unwrap(), Arc::new(StringType));
    }
    setup.store.forget();
    let reader = setup
        .manager_with(&[AUTOMATIC], options(&setup, true))
        .unwrap();
    reader.get_configuration().set_query_cache(query_cache);

    assert_eq!(loaded(&reader), 0);
    let result = run_now(reader.create_query(&dql).get_array_result());
    assert_eq!(result.unwrap(), expected());
    assert_eq!(loaded(&reader), 0);
    assert_text("first secret", &get(&find(&*reader, AUTOMATIC), "first"));
}

#[rstest]
#[case::without_a_types_cache(false)]
#[case::with_a_types_cache(true)]
fn testFindingTheTypesLeavesTheMetadataOfTheManagerUnloaded(#[case] with_types_cache: bool) {
    const ROOT: &str = "Automatic\\JoinedRecord";
    const CHILD: &str = "Automatic\\JoinedChild";
    let setup = Setup::new();
    let options = Options {
        cache: Some(orm_cache()),
        listener: Some(setup.listener(with_types_cache.then(types_cache))),
        ..Options::default()
    };
    let manager = setup.manager_with(&[ROOT, CHILD], options).unwrap();
    assert_eq!(loaded(&manager), 0);

    create_schema(&manager, &[ROOT, CHILD]);
    let secrets = [("rootValue", "root secret"), ("childValue", "child secret")];
    save(&*manager, &[&entity(CHILD, &secrets)]);
    manager.clear().unwrap();
    let read = find(&*manager, CHILD);
    for (name, secret) in secrets {
        assert_text(secret, &get(&read, name));
    }
}

#[test]
fn testAListenerRenamingColumnsAfterThisOneKeepsValuesReadableFromWarmCaches() {
    let setup = Setup::new();
    let (metadata_cache, types_cache) = (orm_cache(), types_cache());
    let writer = setup.renaming_manager(&metadata_cache, &types_cache, false);
    create_schema(&writer, &[AUTOMATIC]);
    save(&*writer, &[&record()]);

    setup.store.forget();
    let reader = setup.renaming_manager(&metadata_cache, &types_cache, false);
    assert_text("first secret", &get(&find(&*reader, AUTOMATIC), "first"));
    let mutated = find(&*setup.manager(&[MUTATED]), MUTATED);
    assert_text("second secret", &get(&mutated, "second"));
}

#[test]
fn testAListenerRenamingColumnsBeforeThisOneLetsTheTypesBeCached() {
    let setup = Setup::new();
    let (metadata_cache, types_cache) = (orm_cache(), types_cache());
    let writer = setup.renaming_manager(&metadata_cache, &types_cache, true);
    create_schema(&writer, &[AUTOMATIC]);
    save(&*writer, &[&record()]);

    setup.store.forget();
    let reader = setup.renaming_manager(&metadata_cache, &types_cache, true);
    assert_eq!(loaded(&reader), 0);
    assert_text("first secret", &get(&find(&*reader, AUTOMATIC), "first"));
    let mutated = find(&*setup.manager(&[MUTATED]), MUTATED);
    assert_text("second secret", &get(&mutated, "second"));
}

#[test]
fn testOmittingTheKeyWithoutAStoreExplainsTheMissingConfiguration() {
    let options = Options {
        listener: Some(EncryptedColumnListener::new(php_array![], None, None)),
        ..Options::default()
    };
    let result = Setup::new().manager_with(&[AUTOMATIC], options);
    assert_throws(
        "LogicException",
        "needs a data key store",
        result.map(|_| ()),
    );
}

#[test]
fn testAnExplicitZeroKeyCanBeUsedBesideAnAutomaticColumn() {
    const EXPLICIT: &str = "Automatic\\ExplicitRecord";
    const NAME: &str = "automatic_test_explicit_zero";
    let mut dbal = DbalConfiguration::new();
    dbal.set_type_provider(Arc::new(TypeRegistry::new()));
    let setup = Setup::with(support::connection(dbal));
    let parent = setup.types().get("string").unwrap();
    let encrypted = EncryptedType::new(parent, setup.envelopes(), "0", Some(b"string"));
    let encrypted: Arc<dyn Type> = Arc::new(encrypted.unwrap());
    setup.set_type(NAME, Arc::clone(&encrypted));
    let types = php_array!["0" => Value::Array(php_array!["string" => NAME])];
    let options = Options {
        listener: Some(EncryptedColumnListener::new(
            types,
            Some(setup.envelopes()),
            None,
        )),
        ..Options::default()
    };
    let manager = setup.manager_with(&[EXPLICIT], options).unwrap();
    create_schema(&manager, &[EXPLICIT]);
    let secrets = [
        ("secret", "explicit secret"),
        ("automatic", "automatic secret"),
    ];
    save(&*manager, &[&entity(EXPLICIT, &secrets)]);
    manager.clear().unwrap();

    let read = find(&*manager, EXPLICIT);
    for (name, secret) in secrets {
        assert_text(secret, &get(&read, name));
    }
    let stored = fetch_one(&setup.connection, "SELECT secret FROM explicit_record");
    let read = encrypted.convert_to_php_value(&stored, setup.platform());
    assert_text("explicit secret", &read.unwrap());
    manager.clear().unwrap();
    setup.execute("UPDATE explicit_record SET secret = automatic_secret");
    Setup::assert_refused(&manager, EXPLICIT);
}

#[test]
fn testAParentAliasStartingWithTheGeneratedPrefixIsStillOpaque() {
    const PREFIX: &str = "Automatic\\PrefixRecord";
    let setup = Setup::new();
    setup.set_type(
        "key_management_auto_v1_application_type",
        Arc::new(StringType),
    );
    let manager = setup.manager(&[PREFIX]);
    create_schema(&manager, &[PREFIX]);
    save(&*manager, &[&entity(PREFIX, &[("secret", "a secret")])]);
    manager.clear().unwrap();

    assert_text("a secret", &get(&find(&*manager, PREFIX), "secret"));
}

#[test]
fn testALaterMetadataListenerCanChangePhysicalNames() {
    let setup = Setup::new();
    let listener = Arc::new(setup.listener(None));
    let manager = setup.entity_manager(
        configuration(&[AUTOMATIC], &Options::default()),
        vec![Arc::clone(&listener) as Arc<_>, Arc::new(Renamer)],
    );
    listener.register(&manager, "default").unwrap();
    create_schema(&manager, &[AUTOMATIC]);
    save(&*manager, &[&record()]);

    setup.store.forget();
    let renamed = find(&*setup.manager(&[MUTATED]), MUTATED);
    assert_text("first secret", &get(&renamed, "first"));
    assert_text("second secret", &get(&renamed, "second"));
}

#[test]
fn testTheConfiguratorRunsThePreviousCallbackBeforeRegisteringTypes() {
    let setup = Setup::new();
    let listener = Arc::new(setup.listener(None));
    let manager = setup.entity_manager(
        configuration(&[AUTOMATIC], &Options::default()),
        vec![Arc::clone(&listener) as Arc<_>],
    );
    let called = Arc::new(AtomicBool::new(false));
    let previous = {
        let (manager, called) = (Arc::downgrade(&manager), Arc::clone(&called));
        Arc::new(move |configured: &Manager| {
            assert!(Arc::ptr_eq(&manager.upgrade().unwrap(), configured));
            assert_eq!(loaded(configured), 0);
            called.store(true, Ordering::Relaxed);
            Ok(())
        })
    };
    ConfigureEncryptedColumns::new(listener, "default", Some(previous))
        .invoke(&manager)
        .unwrap();

    assert!(called.load(Ordering::Relaxed));
    create_schema(&manager, &[AUTOMATIC]);
    save(
        &*manager,
        &[&entity(AUTOMATIC, &[("first", "configured secret")])],
    );
    manager.clear().unwrap();
    assert_text(
        "configured secret",
        &get(&find(&*manager, AUTOMATIC), "first"),
    );
}
