//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Tests\Inbox\DoctrineInboxTest.php.
//!
//! On an in-memory SQLite database (`MESSENGER_DOCTRINE_DSN` names
//! another one).
//!
//! Upstream: symfony/doctrine-messenger Tests/Inbox/DoctrineInboxTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, Value};
use php2rs_rustfony_doctrine_messenger::inbox::DoctrineInbox;
use php2rs_rustfony_doctrine_messenger::transport::DbalConnection;
use php2rs_rustfony_doctrine_messenger::transport::dbal::run;
use php2rust_doctrine_dbal::schema::AbstractSchemaManager as _;
use php2rust_doctrine_dbal::types::Types;
use php2rust_doctrine_dbal::{ParameterTypes, WrapperParameterType};
use symfony_messenger::inbox::InboxInterface;
use symfony_messenger::transport::SetupableTransportInterface as _;

use crate::support::{
    MockDbal, driver_connection, empty_schema, execute, fetch_first_column, from_now, map,
};

type DbalConn = php2rust_doctrine_dbal::Connection;

/// `setUp()`.
fn set_up() -> Arc<DbalConn> {
    let connection = driver_connection(None);
    execute(&connection, "DROP TABLE IF EXISTS messenger_inbox");
    connection
}

/// `createInbox($retention, $gcProbability)`.
fn create_inbox_with(
    connection: &Arc<DbalConn>,
    retention: i64,
    gc_probability: f64,
) -> DoctrineInbox {
    let inbox = DoctrineInbox::new(
        Arc::clone(connection) as Arc<dyn DbalConnection>,
        "messenger_inbox",
        retention,
        gc_probability,
    );
    inbox.setup().unwrap();
    inbox
}

/// `createInbox()`.
fn create_inbox(connection: &Arc<DbalConn>) -> DoctrineInbox {
    create_inbox_with(connection, 604_800, 0.0)
}

fn begin(connection: &DbalConn) {
    run(connection.begin_transaction()).unwrap();
}

fn commit(connection: &DbalConn) {
    run(connection.commit()).unwrap();
}

fn roll_back(connection: &DbalConn) {
    run(connection.roll_back()).unwrap();
}

#[test]
fn testAMessageIsRecordedOnce() {
    let connection = set_up();
    let inbox = create_inbox(&connection);

    begin(&connection);
    assert!(inbox.record("orders", "id-1").unwrap());
    assert!(!inbox.record("orders", "id-1").unwrap());
    commit(&connection);

    begin(&connection);
    assert!(!inbox.record("orders", "id-1").unwrap());
    roll_back(&connection);
}

#[test]
fn testEachConsumerRecordsTheMessage() {
    let connection = set_up();
    let inbox = create_inbox(&connection);

    begin(&connection);
    assert!(inbox.record("orders", "id-1").unwrap());
    assert!(inbox.record("invoices", "id-1").unwrap());
    commit(&connection);
}

#[test]
fn testARolledBackRecordIsDiscarded() {
    let connection = set_up();
    let inbox = create_inbox(&connection);

    begin(&connection);
    assert!(inbox.record("orders", "id-1").unwrap());
    roll_back(&connection);

    begin(&connection);
    assert!(inbox.record("orders", "id-1").unwrap());
    commit(&connection);
}

#[test]
fn testTheTransactionStaysUsableAfterAMessageWasRecordedAlready() {
    let connection = set_up();
    let inbox = create_inbox(&connection);

    begin(&connection);
    inbox.record("orders", "id-1").unwrap();
    commit(&connection);

    begin(&connection);
    assert!(!inbox.record("orders", "id-1").unwrap());
    assert!(inbox.record("orders", "id-2").unwrap());
    commit(&connection);

    assert_eq!(
        vec!["id-1", "id-2"],
        fetch_first_column(
            &connection,
            "SELECT message_id FROM messenger_inbox ORDER BY message_id"
        )
    );
}

#[test]
fn testRecordingNeedsATransaction() {
    let connection = set_up();
    let inbox = create_inbox(&connection);

    let Err(e) = inbox.record("orders", "id-1") else {
        panic!("recording outside of a transaction should fail");
    };
    assert!(e.is_a("Symfony\\Component\\Messenger\\Exception\\LogicException"));
    assert_eq!(
        "Cannot record message \"id-1\" for \"orders\" outside of a database transaction. Run the handlers in a transaction on the connection of the inbox, as the \"doctrine_transaction\" middleware does.",
        e.message().to_string()
    );
}

#[test]
fn testAForgottenMessageCanBeRecordedAgain() {
    let connection = set_up();
    let inbox = create_inbox(&connection);

    begin(&connection);
    inbox.record("orders", "id-1").unwrap();
    inbox.forget("orders", "id-1").unwrap();
    assert!(inbox.record("orders", "id-1").unwrap());
    commit(&connection);
}

#[test]
fn testRecordingRemovesTheExpiredRecordsOfTheConsumer() {
    let connection = set_up();
    let inbox = create_inbox_with(&connection, 60, 1.0);

    let mut types = ParameterTypes::new();
    types.insert(
        Key::from("handled_at"),
        WrapperParameterType::from(Types::DATETIME_IMMUTABLE),
    );
    for (consumer, message_id, seconds) in [
        ("orders", "old", -61),
        ("orders", "recent", -59),
        ("invoices", "old", -61),
    ] {
        let data = map(vec![
            ("consumer", Value::from(consumer)),
            ("message_id", Value::from(message_id)),
            ("handled_at", from_now(seconds).object()),
        ]);
        run(connection.insert("messenger_inbox", &data, &types)).unwrap();
    }

    begin(&connection);
    inbox.record("orders", "new").unwrap();
    commit(&connection);

    assert_eq!(
        vec!["invoices old", "orders new", "orders recent"],
        fetch_first_column(
            &connection,
            "SELECT consumer || ' ' || message_id FROM messenger_inbox ORDER BY consumer, message_id"
        )
    );
}

#[test]
fn testSetupCanRunAgain() {
    let connection = set_up();
    let inbox = create_inbox(&connection);
    inbox.setup().unwrap();

    let schema_manager = run(connection.create_schema_manager()).unwrap();
    assert!(run(schema_manager.tables_exist(&["messenger_inbox"])).unwrap());
}

#[test]
fn testConfigureSchemaAddsTheTable() {
    let connection = set_up();
    let inbox = DoctrineInbox::new(
        Arc::clone(&connection) as Arc<dyn DbalConnection>,
        "my_inbox",
        DoctrineInbox::RETENTION,
        DoctrineInbox::GC_PROBABILITY,
    );

    let schema = inbox
        .configure_schema(empty_schema(), connection.as_ref(), &mut |_| true)
        .unwrap();

    assert!(schema.has_table("my_inbox"));
    let table = schema.get_table("my_inbox").unwrap();
    assert!(table.has_column("consumer"));
    assert!(table.has_column("message_id"));
    assert!(table.has_column("handled_at"));
}

#[test]
fn testConfigureSchemaSkipsAnotherDatabase() {
    let inbox = DoctrineInbox::on(set_up());
    let other_connection = MockDbal::new();

    let schema = inbox
        .configure_schema(empty_schema(), &other_connection, &mut |_| false)
        .unwrap();

    assert!(!schema.has_table("messenger_inbox"));
}
