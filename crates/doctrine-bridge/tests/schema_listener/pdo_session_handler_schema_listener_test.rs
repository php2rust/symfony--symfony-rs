//! Port of `PdoSessionHandlerSchemaListenerTest`. The session handler of
//! the first two tests is a mock of
//! `PdoSessionHandler::configureSchema()`.
//!
//! Upstream: symfony/doctrine-bridge Tests/SchemaListener/PdoSessionHandlerSchemaListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_doctrine_bridge::schema_listener::{
    PdoSessionHandlerSchemaListener, SchemaConfigurable,
};
use php2rust_doctrine_dbal::DriverManager;
use php2rust_doctrine_dbal::schema::Schema;
use rstest::rstest;
use symfony_http_foundation::session::storage::handler::pdo_session_handler::{
    Options, PdoOrDsn, PdoSessionHandler,
};
use symfony_php_pdo::Pdo;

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

#[rstest]
fn testPostGenerateSchemaWithDifferentDatabaseDoesNotThrow() {
    let entity_manager = create_test_entity_manager(None);
    let event = php2rust_doctrine_orm::tools::event::GenerateSchemaEventArgs::new(
        entity_manager,
        new_schema(),
    );

    let session_pdo = Pdo::new("sqlite::memory:", None, None).unwrap();
    let session_handler =
        PdoSessionHandler::new(PdoOrDsn::Pdo(Arc::new(session_pdo)), Options::default()).unwrap();
    let subscriber = PdoSessionHandlerSchemaListener::new(Arc::new(session_handler));

    // When the session handler uses a different PDO connection than Doctrine's,
    // the schema listener must not fail (it should just detect databases differ).
    subscriber.post_generate_schema(&event).unwrap();

    assert!(!has_table(&event, "sessions"));
}

/// Not upstream's: the handler on the connection's own database adds its
/// table.
#[test]
fn a_handler_on_the_same_database_adds_its_table() {
    let dir = std::env::temp_dir().join(format!("sf_bridge_sessions_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("app.sqlite");
    let path = path.to_str().unwrap();
    let mut params = PhpArray::new();
    params.insert("driver", Value::from("pdo_sqlite"));
    params.insert("path", Value::from(path));
    let connection = Arc::new(DriverManager::get_connection(params, None).unwrap());
    let event = event(&connection, new_schema());

    let handler = PdoSessionHandler::new(
        PdoOrDsn::Dsn(format!("sqlite:{path}")),
        Options {
            db_table: "app_sessions".to_owned(),
            ..Options::default()
        },
    )
    .unwrap();
    PdoSessionHandlerSchemaListener::new(Arc::new(handler))
        .post_generate_schema(&event)
        .unwrap();

    assert!(has_table(&event, "app_sessions"));
    drop(event);
    drop(connection);
    let _ = std::fs::remove_dir_all(&dir);
}
