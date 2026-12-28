//! Port of `DoctrineDbalCacheAdapterSchemaListenerTest`. The adapter is a
//! mock of its `configureSchema()`.
//!
//! Upstream: symfony/doctrine-bridge Tests/SchemaListener/DoctrineDbalCacheAdapterSchemaListenerTest.php

use std::sync::Arc;

use php2rs_rustfony_doctrine_bridge::schema_listener::{
    DoctrineDbalCacheAdapterSchemaListener, SchemaConfigurator,
};
use rstest::rstest;

use super::{ConfiguratorMock, add_table, connection, event, has_table, new_schema, table};

#[rstest]
fn testPostGenerateSchema() {
    let dbal_connection = connection(&[]);
    let event = event(&dbal_connection, new_schema());

    let dbal_adapter = Arc::new(ConfiguratorMock::new());

    let subscriber = DoctrineDbalCacheAdapterSchemaListener::new(vec![
        Arc::clone(&dbal_adapter) as Arc<dyn SchemaConfigurator>
    ]);
    subscriber.post_generate_schema(&event).unwrap();

    assert_eq!(
        (
            dbal_adapter.calls(),
            dbal_adapter.got_connection(&dbal_connection),
            dbal_adapter.got_schema()
        ),
        (1, true, Some((0, 0)))
    );
}

#[rstest]
fn testPostGenerateSchemaRespectsSchemaFilter() {
    let dbal_connection = connection(&["cache_items"]);
    let event = event(&dbal_connection, new_schema());

    let dbal_adapter = ConfiguratorMock::returning(|schema| {
        add_table(schema, table("cache_items", "item_id", "string", false))
    });

    let listener = DoctrineDbalCacheAdapterSchemaListener::new(vec![Arc::new(dbal_adapter)]);
    listener.post_generate_schema(&event).unwrap();

    assert!(!has_table(&event, "cache_items"));
}
