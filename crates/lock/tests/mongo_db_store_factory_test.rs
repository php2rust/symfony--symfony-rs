//! Upstream: symfony/lock Tests/Store/MongoDbStoreFactoryTest.php
//!
//! The `MongoDB\Collection` mock is `MongoDbStoreTest`'s; its manager
//! (upstream's `new Manager()`) is never used, so it does not connect.

use std::sync::Arc;

use php2rs_rustfony_lock::store::StoreFactory;
use php2rs_rustfony_lock::store::mongo_db_store::{self, CollectionInterface};
use php2rs_rustfony_lock::store::store_factory::Connection;

use crate::mongo_db_store_test::CollectionMock;

#[test]
fn testCreateMongoDbCollectionStore() {
    let collection = Arc::new(CollectionMock::default());

    let store = StoreFactory::create_store_for(Connection::MongoDbCollection(
        Arc::clone(&collection) as Arc<dyn CollectionInterface>,
    ))
    .unwrap();

    assert_eq!(mongo_db_store::CLASS, store.debug_type());
    collection.assert_each_called_once();
}

#[test]
fn testCreateMongoDbCollectionStoreAsDsn() {
    let store = StoreFactory::create_store("mongodb://localhost/test?collection=lock").unwrap();

    assert_eq!(mongo_db_store::CLASS, store.debug_type());
}
