//! Port of `MessengerInboxDoctrineSchemaListenerTest`.
//!
//! Upstream: symfony/doctrine-bridge Tests/SchemaListener/MessengerInboxDoctrineSchemaListenerTest.php

use std::sync::Arc;

use php2rs_rustfony_doctrine_bridge::schema_listener::{
    MessengerInboxDoctrineSchemaListener, SchemaConfigurable,
};
use php2rust_doctrine_dbal::Connection;
use rstest::rstest;
use symfony_doctrine_messenger::inbox::DoctrineInbox;

use super::{connection, event, has_table, new_schema};

/// `new DoctrineInbox($connection, $tableName)`.
fn inbox(connection: &Arc<Connection>, table_name: &str) -> Arc<dyn SchemaConfigurable> {
    Arc::new(DoctrineInbox::new(
        Arc::clone(connection) as _,
        table_name,
        DoctrineInbox::RETENTION,
        DoctrineInbox::GC_PROBABILITY,
    ))
}

#[rstest]
fn testPostGenerateSchema() {
    let connection = connection(&[]);
    let event = event(&connection, new_schema());

    let listener = MessengerInboxDoctrineSchemaListener::new(vec![
        inbox(&connection, "orders_inbox"),
        inbox(&connection, "invoices_inbox"),
    ]);
    listener.post_generate_schema(&event).unwrap();

    assert_eq!(
        (true, true),
        (
            has_table(&event, "orders_inbox"),
            has_table(&event, "invoices_inbox")
        )
    );
}

#[rstest]
fn testPostGenerateSchemaRespectsSchemaFilter() {
    let connection = connection(&["messenger_inbox"]);
    let event = event(&connection, new_schema());

    let listener = MessengerInboxDoctrineSchemaListener::new(vec![Arc::new(DoctrineInbox::on(
        Arc::clone(&connection) as _,
    ))]);
    listener.post_generate_schema(&event).unwrap();

    assert!(!has_table(&event, "messenger_inbox"));
}
