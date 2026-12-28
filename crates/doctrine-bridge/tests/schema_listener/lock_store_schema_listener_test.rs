//! Port of `LockStoreSchemaListenerTest`. The store is a mock of
//! `DoctrineDbalStore::configureSchema()`.
//!
//! Upstream: symfony/doctrine-bridge Tests/SchemaListener/LockStoreSchemaListenerTest.php

use std::sync::Arc;

use php2rs_rustfony_doctrine_bridge::schema_listener::{
    LockStoreSchemaListener, SchemaConfigurable,
};
use rstest::rstest;

use super::{ConfiguratorMock, add_table, connection, event, has_table, new_schema, table};

#[rstest]
fn testPostGenerateSchemaLockPdo() {
    let dbal_connection = connection(&[]);
    let event = event(&dbal_connection, new_schema());

    let lock_store = Arc::new(ConfiguratorMock::new());

    let subscriber =
        LockStoreSchemaListener::new(vec![Arc::clone(&lock_store) as Arc<dyn SchemaConfigurable>]);
    subscriber.post_generate_schema(&event).unwrap();

    assert_eq!(
        (lock_store.calls(), lock_store.got_schema()),
        (1, Some((0, 0)))
    );
}

#[rstest]
fn testPostGenerateSchemaRespectsSchemaFilter() {
    let dbal_connection = connection(&["lock_keys"]);
    let event = event(&dbal_connection, new_schema());

    let lock_store = ConfiguratorMock::returning(|schema| {
        add_table(schema, table("lock_keys", "key_id", "string", false))
    });

    let listener = LockStoreSchemaListener::new(vec![Arc::new(lock_store)]);
    listener.post_generate_schema(&event).unwrap();

    assert!(!has_table(&event, "lock_keys"));
}
