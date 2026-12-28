//! Port of the `SchemaListener` namespace: ORM `postGenerateSchema`
//! listeners that add the tables of other DBAL users (cache adapter, lock
//! store, messenger transport and inbox, session handler, remember-me token
//! provider) to the schema the ORM generates, without the tables the
//! connection's schema assets filter excludes.
//!
//! Upstream's listeners keep only the objects of one class
//! (`instanceof DoctrineDbalStore`, ...). Here an object says so through
//! [`SchemaConfigurable`]: it gives its [`SchemaConfigurator`] (its
//! `configureSchema()`), or `None`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge SchemaListener/AbstractSchemaListener.php

#[cfg(any(
    feature = "cache",
    feature = "doctrine-messenger",
    feature = "lock",
    feature = "security",
    feature = "session"
))]
mod configurators;
mod listeners;

use std::sync::Arc;

pub use listeners::{
    DoctrineDbalCacheAdapterSchemaListener, LockStoreSchemaListener,
    MessengerInboxDoctrineSchemaListener, MessengerTransportDoctrineSchemaListener,
    PdoSessionHandlerSchemaListener, RememberMeTokenProviderDoctrineSchemaListener,
};
use php2rs_compatibility_tools::value::url::bin2hex;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rust_doctrine_dbal::schema::name::UnqualifiedName;
use php2rust_doctrine_dbal::schema::{
    AbstractSchemaManager, Column, PrimaryKeyConstraint, Schema, Table,
};
use php2rust_doctrine_dbal::{
    Connection, Exception, ParameterType, ParameterTypes, WrapperParameterType,
};
use php2rust_doctrine_orm::run_now::run_now;

/// A DBAL exception as a thrown PHP exception.
fn dbal_thrown(e: &Exception) -> Thrown {
    Thrown::new(e.class(), e.message().clone(), 0)
}

/// Runs a DBAL call now (the ported drivers never suspend).
fn run<T>(future: impl Future<Output = Result<T, Exception>>) -> Result<T, Thrown> {
    run_now(async { Ok(future.await) })?.map_err(|e| dbal_thrown(&e))
}

/// A `configureSchema()` method: adds the object's tables to `schema` and
/// returns the (possibly new) schema. `connection` is the ORM's
/// connection; an object whose upstream method does not take it (lock
/// store, session handler) ignores it.
pub trait SchemaConfigurator: Send + Sync {
    /// `configureSchema($schema, $connection, $isSameDatabase)`.
    ///
    /// # Errors
    ///
    /// What the object's `configureSchema()` throws.
    fn configure_schema(
        &self,
        schema: Schema,
        connection: &Arc<Connection>,
        is_same_database: &IsSameDatabaseChecker,
    ) -> Result<Schema, Thrown>;
}

/// An object a listener gets: `$object instanceof <the class whose
/// table it adds>`, as its [`SchemaConfigurator`].
pub trait SchemaConfigurable: Send + Sync {
    /// The object's `configureSchema()`, or `None` when the listener
    /// skips it.
    fn schema_configurator(&self) -> Option<&dyn SchemaConfigurator>;
}

/// `getIsSameDatabaseChecker($connection)`: tells whether a statement
/// runner reaches the same database as the connection.
#[derive(Clone)]
pub struct IsSameDatabaseChecker {
    connection: Arc<Connection>,
}

impl std::fmt::Debug for IsSameDatabaseChecker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IsSameDatabaseChecker")
            .finish_non_exhaustive()
    }
}

/// The table name of the check.
const CHECK_TABLE: &str = "schema_subscriber_check_";

fn string_types() -> ParameterTypes {
    let mut types = ParameterTypes::new();
    types.insert(
        php2rs_compatibility_tools::value::Key::from("key"),
        WrapperParameterType::Parameter(ParameterType::String),
    );
    types
}

fn check_table() -> Result<Table, Exception> {
    Table::editor()
        .set_unquoted_name(CHECK_TABLE, None)
        .add_column(
            Column::editor()
                .set_unquoted_name("id")
                .set_type_name("integer")
                .set_autoincrement(true)
                .set_not_null(true)
                .create()?,
        )
        .add_column(
            Column::editor()
                .set_unquoted_name("random_key")
                .set_type_name("string")
                .set_length(Some(14))
                .set_not_null(true)
                .create()?,
        )
        .add_primary_key_constraint(PrimaryKeyConstraint::new(
            None,
            vec![UnqualifiedName::unquoted("id")?],
            true,
        )?)
        .create()
}

impl IsSameDatabaseChecker {
    /// The checker of `connection`.
    #[must_use]
    pub fn new(connection: Arc<Connection>) -> Self {
        Self { connection }
    }

    /// `$isSameDatabase($exec)`: inserts a random key in a check table
    /// through the connection, deletes it through `exec`, and tells
    /// whether it is gone. An error of `exec` is ignored (upstream
    /// catches the driver's exceptions).
    ///
    /// # Errors
    ///
    /// The connection's DBAL exceptions, and PHP's `RandomException` when
    /// the OS has no random bytes.
    pub fn check<E>(&self, exec: &dyn Fn(&str) -> Result<i64, E>) -> Result<bool, Thrown> {
        let connection = &*self.connection;
        let schema_manager = run(connection.create_schema_manager())?;
        let mut bytes = [0_u8; 7];
        getrandom::fill(&mut bytes).map_err(|_| {
            Thrown::new(
                "Random\\RandomException",
                "Could not gather sufficient random data",
                0,
            )
        })?;
        let key = String::from_utf8_lossy(&bin2hex(&bytes)).into_owned();

        let table = check_table().map_err(|e| dbal_thrown(&e))?;
        if let Err(e) = run_now(async { Ok(schema_manager.create_table(&table).await) })?
            && !e.is_instance_of(Exception::DATABASE_OBJECT_EXISTS_EXCEPTION)
        {
            return Err(dbal_thrown(&e));
        }

        let mut params = PhpArray::new();
        params.insert("key", Value::from(key.as_str()));
        run(connection.execute_statement(
            "INSERT INTO schema_subscriber_check_ (random_key) VALUES (:key)",
            &params,
            &string_types(),
        ))?;

        let platform = run(connection.get_database_platform())?;
        let _ = exec(&format!(
            "DELETE FROM schema_subscriber_check_ WHERE random_key = {}",
            platform.quote_string_literal(&key)
        ));

        let deleted = run(connection.execute_statement(
            "DELETE FROM schema_subscriber_check_ WHERE random_key = :key",
            &params,
            &string_types(),
        ));

        // finally
        let mut count = run(connection.execute_query(
            "SELECT count(id) FROM schema_subscriber_check_",
            &PhpArray::new(),
            &ParameterTypes::new(),
        ))?;
        let remaining = count.fetch_one().map_err(|e| dbal_thrown(&e))?;
        drop(count);
        if !remaining.is_some_and(|v| v.is_truthy())
            && let Err(e) = run_now(async { Ok(schema_manager.drop_table(CHECK_TABLE).await) })?
            && !e.is_instance_of(Exception::DATABASE_OBJECT_NOT_FOUND_EXCEPTION)
        {
            return Err(dbal_thrown(&e));
        }

        Ok(deleted? == 0)
    }
}

/// `$object instanceof NamedObject ? $object->getObjectName()->toString()
/// : $object->getName()`.
fn table_name(table: &Table) -> Result<String, Thrown> {
    table
        .get_object_name()
        .map(|name| name.to_string())
        .map_err(|e| dbal_thrown(&e))
}

/// `filterSchemaChanges($schema, $connection, $configurator)`: the schema
/// `configurator` returns, without the new tables and sequences that the
/// connection's schema assets filter rejects.
///
/// # Errors
///
/// What `configurator` throws, and DBAL's exceptions of editing the schema.
pub fn filter_schema_changes(
    schema: Schema,
    connection: &Connection,
    configurator: impl FnOnce(Schema) -> Result<Schema, Thrown>,
) -> Result<Schema, Thrown> {
    let filter = connection.get_configuration().get_schema_assets_filter();

    let previous_table_names = schema
        .get_tables()
        .into_iter()
        .map(table_name)
        .collect::<Result<Vec<_>, _>>()?;
    let previous_sequence_names: Vec<String> = schema
        .get_sequences()
        .into_iter()
        .map(|sequence| sequence.get_object_name().map(|name| name.to_string()))
        .collect::<Result<_, _>>()
        .map_err(|e| dbal_thrown(&e))?;

    let new_schema = configurator(schema)?;

    let mut tables_to_filter = Vec::new();
    for table in new_schema.get_tables() {
        let name = table_name(table)?;
        if !previous_table_names.contains(&name) && !filter(&name) {
            tables_to_filter.push(table.get_object_name().map_err(|e| dbal_thrown(&e))?);
        }
    }

    let mut sequences_to_filter = Vec::new();
    for sequence in new_schema.get_sequences() {
        let object_name = sequence.get_object_name().map_err(|e| dbal_thrown(&e))?;
        let name = object_name.to_string();
        if !previous_sequence_names.contains(&name) && !filter(&name) {
            sequences_to_filter.push(object_name);
        }
    }

    if tables_to_filter.is_empty() && sequences_to_filter.is_empty() {
        return Ok(new_schema);
    }
    let mut editor = new_schema.edit();
    for table in &tables_to_filter {
        editor = editor.drop_table(table);
    }
    for sequence in &sequences_to_filter {
        editor = editor.drop_sequence(sequence);
    }
    editor.create().map_err(|e| dbal_thrown(&e))
}
