//! Tests of the schema listeners, and their shared setup: upstream's
//! stubs of the DBAL connection and the entity manager are a real
//! in-memory `SQLite` connection (with the test's schema assets filter)
//! and a real entity manager over it.
//!
//! Upstream: none

mod abstract_schema_listener_test;
mod doctrine_dbal_cache_adapter_schema_listener_test;
mod lock_store_schema_listener_test;
mod messenger_inbox_doctrine_schema_listener_test;
mod messenger_transport_doctrine_schema_listener_test;
mod pdo_session_handler_schema_listener_test;
mod remember_me_token_provider_doctrine_schema_listener_test;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_rustfony_doctrine_bridge::schema_listener::{
    IsSameDatabaseChecker, SchemaConfigurable, SchemaConfigurator,
};
use php2rust_doctrine_dbal::schema::{Column, Schema, Sequence, Table};
use php2rust_doctrine_dbal::{Configuration, Connection, DriverManager};
use php2rust_doctrine_event_manager::EventManager;
use php2rust_doctrine_orm::entity_manager::EntityManager;
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::tools::event::GenerateSchemaEventArgs;

use crate::doctrine_test_helper::create_test_configuration;

/// A DBAL connection to a new in-memory `SQLite` database, with
/// `setSchemaAssetsFilter()` when the test excludes assets.
pub fn connection(excluded: &[&'static str]) -> Arc<Connection> {
    let configuration = Configuration::new();
    if !excluded.is_empty() {
        let excluded = excluded.to_vec();
        configuration
            .set_schema_assets_filter(Arc::new(move |name: &str| !excluded.contains(&name)));
    }
    let mut params = PhpArray::new();
    params.insert("driver", Value::string("pdo_sqlite"));
    params.insert("memory", Value::Bool(true));
    Arc::new(DriverManager::get_connection(params, Some(configuration)).unwrap())
}

/// `new GenerateSchemaEventArgs($entityManager, $schema)`, the entity
/// manager's connection being `connection`.
pub fn event(connection: &Arc<Connection>, schema: Schema) -> GenerateSchemaEventArgs {
    let em: Arc<dyn EntityManagerInterface> = EntityManager::create(
        Arc::clone(connection),
        create_test_configuration(),
        Some(Arc::new(EventManager::new())),
    )
    .unwrap();
    GenerateSchemaEventArgs::new(em, schema)
}

/// `Table::editor()->setUnquotedName($table)->addColumn(Column::editor()
/// ->setUnquotedName($column)->setTypeName($type)...)->create()`.
pub fn table(name: &str, column: &str, type_name: &str, autoincrement: bool) -> Table {
    Table::editor()
        .set_unquoted_name(name, None)
        .add_column(
            Column::editor()
                .set_unquoted_name(column)
                .set_type_name(type_name)
                .set_autoincrement(autoincrement)
                .create()
                .unwrap(),
        )
        .create()
        .unwrap()
}

/// `$schema->edit()->addTable($table)->create()`.
pub fn add_table(schema: &Schema, table: Table) -> Schema {
    schema.edit().add_table(table).create().unwrap()
}

/// `new Schema()`.
pub fn new_schema() -> Schema {
    Schema::new(Vec::new(), Vec::new(), None, &[]).unwrap()
}

/// `new Sequence($name)`.
pub fn sequence(name: &str) -> Sequence {
    Sequence::new(name)
}

/// `$this->createMock(<class>::class)` with `configureSchema()`: counts
/// its calls, records the connection and the schema it got, and returns
/// what `callback` makes of the schema (the schema itself by default).
pub struct ConfiguratorMock {
    pub calls: AtomicUsize,
    pub connection: Mutex<Option<Arc<Connection>>>,
    pub schema: Mutex<Option<Schema>>,
    callback: fn(&Schema) -> Schema,
}

impl ConfiguratorMock {
    pub fn new() -> Self {
        Self::returning(Schema::clone)
    }

    /// `->willReturnCallback($callback)`.
    pub fn returning(callback: fn(&Schema) -> Schema) -> Self {
        Self {
            calls: AtomicUsize::new(0),
            connection: Mutex::new(None),
            schema: Mutex::new(None),
            callback,
        }
    }

    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    /// Whether the call got `connection`.
    pub fn got_connection(&self, connection: &Arc<Connection>) -> bool {
        self.connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .is_some_and(|got| Arc::ptr_eq(got, connection))
    }

    /// The table and sequence counts of the schema the call got.
    pub fn got_schema(&self) -> Option<(usize, usize)> {
        self.schema
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .map(|schema| (schema.get_tables().len(), schema.get_sequences().len()))
    }
}

impl SchemaConfigurator for ConfiguratorMock {
    fn configure_schema(
        &self,
        schema: Schema,
        connection: &Arc<Connection>,
        _is_same_database: &IsSameDatabaseChecker,
    ) -> Result<Schema, Thrown> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        *self
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(Arc::clone(connection));
        let result = (self.callback)(&schema);
        *self.schema.lock().unwrap_or_else(PoisonError::into_inner) = Some(schema);
        Ok(result)
    }
}

impl SchemaConfigurable for ConfiguratorMock {
    fn schema_configurator(&self) -> Option<&dyn SchemaConfigurator> {
        Some(self)
    }
}

/// An object of another class (`$this->createMock(TransportInterface::class)`
/// with `expects($this->never())->method($this->anything())`).
pub struct OtherClass;

impl SchemaConfigurable for OtherClass {
    fn schema_configurator(&self) -> Option<&dyn SchemaConfigurator> {
        None
    }
}

/// `$event->getSchema()->hasTable($name)`.
pub fn has_table(event: &GenerateSchemaEventArgs, name: &str) -> bool {
    event.with_schema(|schema| schema.has_table(name))
}

/// `$event->getSchema()->hasSequence($name)`.
pub fn has_sequence(event: &GenerateSchemaEventArgs, name: &str) -> bool {
    event.with_schema(|schema| schema.has_sequence(name))
}
