//! Upstream: symfony/lock Tests/Store/ZookeeperStoreFactoryTest.php
//!
//! The `\Zookeeper` stub is a client that is never used: it connects on
//! its first call.

use std::sync::Arc;

use php2rs_rustfony_lock::store::store_factory::Connection;
use php2rs_rustfony_lock::store::{StoreFactory, zookeeper_store};
use php2rs_rustfony_lock::zookeeper::Zookeeper;

#[test]
fn testCreateZooKeeperStore() {
    let store = StoreFactory::create_store_for(Connection::Zookeeper(Arc::new(Zookeeper::new(""))))
        .unwrap();

    assert_eq!(zookeeper_store::CLASS, store.debug_type());
}

#[test]
fn testCreateZooKeeperStoreAsDsn() {
    let store = StoreFactory::create_store("zookeeper://localhost:2181").unwrap();

    assert_eq!(zookeeper_store::CLASS, store.debug_type());
}

#[test]
fn testCreateZooKeeperStoreWithMultipleHosts() {
    let store = StoreFactory::create_store("zookeeper://localhost01,localhost02:2181").unwrap();

    assert_eq!(zookeeper_store::CLASS, store.debug_type());
}
