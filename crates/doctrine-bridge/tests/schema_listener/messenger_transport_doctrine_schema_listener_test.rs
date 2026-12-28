//! Port of `MessengerTransportDoctrineSchemaListenerTest`. The doctrine
//! transport is a mock of its `configureSchema()`; the other transport
//! is of another class.
//!
//! Upstream: symfony/doctrine-bridge Tests/SchemaListener/MessengerTransportDoctrineSchemaListenerTest.php

use std::sync::Arc;

use php2rs_rustfony_doctrine_bridge::schema_listener::{
    MessengerTransportDoctrineSchemaListener, SchemaConfigurable,
};
use php2rust_doctrine_dbal::schema::Schema;
use rstest::rstest;

use super::{
    ConfiguratorMock, OtherClass, add_table, connection, event, has_sequence, has_table,
    new_schema, sequence, table,
};

/// `buildMessengerMessagesTable()`.
fn messenger_messages_table() -> php2rust_doctrine_dbal::schema::Table {
    table("messenger_messages", "id", "integer", true)
}

/// `addMessengerMessages()`.
fn add_messenger_messages(schema: &Schema) -> Schema {
    add_table(schema, messenger_messages_table())
}

/// `addMessengerMessagesWithSequence()`.
fn add_messenger_messages_with_sequence(schema: &Schema) -> Schema {
    schema
        .edit()
        .add_table(messenger_messages_table())
        .add_sequence(sequence("messenger_messages_seq"))
        .create()
        .unwrap()
}

#[rstest]
fn testPostGenerateSchema() {
    let dbal_connection = connection(&[]);
    let event = event(&dbal_connection, new_schema());

    let doctrine_transport = Arc::new(ConfiguratorMock::new());
    let other_transport: Arc<dyn SchemaConfigurable> = Arc::new(OtherClass);

    let subscriber = MessengerTransportDoctrineSchemaListener::new(vec![
        Arc::clone(&doctrine_transport) as Arc<dyn SchemaConfigurable>,
        other_transport,
    ]);
    subscriber.post_generate_schema(&event).unwrap();

    assert_eq!(
        (
            doctrine_transport.calls(),
            doctrine_transport.got_connection(&dbal_connection),
            doctrine_transport.got_schema(),
        ),
        (1, true, Some((0, 0)))
    );
}

#[rstest]
fn testPostGenerateSchemaRespectsSchemaFilter() {
    let dbal_connection = connection(&["messenger_messages"]);
    let event = event(&dbal_connection, new_schema());

    let doctrine_transport = ConfiguratorMock::returning(add_messenger_messages);

    let listener =
        MessengerTransportDoctrineSchemaListener::new(vec![Arc::new(doctrine_transport)]);
    listener.post_generate_schema(&event).unwrap();

    assert!(!has_table(&event, "messenger_messages"));
}

#[rstest]
fn testPostGenerateSchemaRespectsSchemaFilterIncludingSequences() {
    let dbal_connection = connection(&["messenger_messages", "messenger_messages_seq"]);
    let event = event(&dbal_connection, new_schema());

    let doctrine_transport = ConfiguratorMock::returning(add_messenger_messages_with_sequence);

    let listener =
        MessengerTransportDoctrineSchemaListener::new(vec![Arc::new(doctrine_transport)]);
    listener.post_generate_schema(&event).unwrap();

    assert_eq!(
        (
            has_table(&event, "messenger_messages"),
            has_sequence(&event, "messenger_messages_seq"),
        ),
        (false, false)
    );
}

#[rstest]
fn testPostGenerateSchemaFilterDoesNotAffectPreExistingSequences() {
    let schema = new_schema()
        .edit()
        .add_sequence(sequence("existing_seq"))
        .create()
        .unwrap();

    let dbal_connection = connection(&[
        "messenger_messages",
        "messenger_messages_seq",
        "existing_seq",
    ]);
    let event = event(&dbal_connection, schema);

    let doctrine_transport = ConfiguratorMock::returning(add_messenger_messages_with_sequence);

    let listener =
        MessengerTransportDoctrineSchemaListener::new(vec![Arc::new(doctrine_transport)]);
    listener.post_generate_schema(&event).unwrap();

    assert_eq!(
        (
            has_table(&event, "messenger_messages"),
            has_sequence(&event, "messenger_messages_seq"),
            has_sequence(&event, "existing_seq"),
        ),
        (false, false, true)
    );
}
