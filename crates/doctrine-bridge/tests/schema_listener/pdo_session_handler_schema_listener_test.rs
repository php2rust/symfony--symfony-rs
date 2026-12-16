//! Port of `PdoSessionHandlerSchemaListenerTest`. The session handler is
//! a mock of `PdoSessionHandler::configureSchema()`; symfony-rs has no
//! `PdoSessionHandler`, so the last test's handler is a stand-in that
//! does what its `configureSchema()` does, over its own in-memory
//! `SQLite` database: the table goes to the schema only when the checker
//! finds the same database.
//!
//! Upstream: symfony/doctrine-bridge Tests/SchemaListener/PdoSessionHandlerSchemaListenerTest.php

use std::sync::Arc;

use php_value::{PhpArray, Thrown};
use php2rust_doctrine_dbal::schema::Schema;
use php2rust_doctrine_dbal::{Connection, ParameterTypes};
use php2rust_doctrine_orm::run_now::run_now;
use rstest::rstest;
use symfony_doctrine_bridge::schema_listener::{
    IsSameDatabaseChecker, PdoSessionHandlerSchemaListener, SchemaConfigurable, SchemaConfigurator,
};

use super::{ConfiguratorMock, add_table, connection, event, has_table, new_schema, table};
use crate::doctrine_test_helper::create_test_entity_manager;

#[rstest]
fn testPostGenerateSchemaPdo() {
    let dbal_connection = connection(&[]);
    let event = event(&dbal_connection, new_schema());

    let pdo_session_handler = Arc::new(ConfiguratorMock::new());

    let subscriber = PdoSessionHandlerSchemaListener::new(
        Arc::clone(&pdo_session_handler) as Arc<dyn SchemaConfigurable>
    );
    subscriber.post_generate_schema(&event).unwrap();

    assert_eq!(
        (
            pdo_session_handler.calls(),
            pdo_session_handler.got_schema()
        ),
        (1, Some((0, 0)))
    );
}

/// The `sessions` table of the session handler.
fn add_sessions(schema: &Schema) -> Schema {
    add_table(schema, table("sessions", "sess_id", "string", false))
}

#[rstest]
fn testPostGenerateSchemaRespectsSchemaFilter() {
    let dbal_connection = connection(&["sessions"]);
    let event = event(&dbal_connection, new_schema());

    let pdo_session_handler = ConfiguratorMock::returning(add_sessions);

    let listener = PdoSessionHandlerSchemaListener::new(Arc::new(pdo_session_handler));
    listener.post_generate_schema(&event).unwrap();

    assert!(!has_table(&event, "sessions"));
}

/// `new PdoSessionHandler(new \PDO('sqlite::memory:'))`: its
/// `configureSchema()` runs `$isSameDatabase($this->pdo->exec(...))` on
/// its own database.
struct SessionHandlerStandIn {
    pdo: Arc<Connection>,
}

impl SchemaConfigurator for SessionHandlerStandIn {
    fn configure_schema(
        &self,
        schema: Schema,
        _connection: &Arc<Connection>,
        is_same_database: &IsSameDatabaseChecker,
    ) -> Result<Schema, Thrown> {
        if schema.has_table("sessions") {
            return Ok(schema);
        }
        let exec = |sql: &str| {
            run_now(async {
                Ok(self
                    .pdo
                    .execute_statement(sql, &PhpArray::new(), &ParameterTypes::new())
                    .await)
            })
            .unwrap()
        };
        if !is_same_database.check(&exec)? {
            return Ok(schema);
        }
        Ok(add_sessions(&schema))
    }
}

impl SchemaConfigurable for SessionHandlerStandIn {
    fn schema_configurator(&self) -> Option<&dyn SchemaConfigurator> {
        Some(self)
    }
}

#[rstest]
fn testPostGenerateSchemaWithDifferentDatabaseDoesNotThrow() {
    let entity_manager = create_test_entity_manager(None);
    let event = php2rust_doctrine_orm::tools::event::GenerateSchemaEventArgs::new(
        entity_manager,
        new_schema(),
    );

    let session_handler = SessionHandlerStandIn {
        pdo: connection(&[]),
    };
    let subscriber = PdoSessionHandlerSchemaListener::new(Arc::new(session_handler));

    // When the session handler uses a different PDO connection than Doctrine's,
    // the schema listener must not fail (it should just detect databases differ).
    subscriber.post_generate_schema(&event).unwrap();

    assert!(!has_table(&event, "sessions"));
}
