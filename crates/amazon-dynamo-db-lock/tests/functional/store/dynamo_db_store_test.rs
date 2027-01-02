//! The store tests of `AbstractStoreTestCase` against a `DynamoDB` server at
//! `LOCK_DYNAMODB_DSN`. Without it they skip, as upstream marks them
//! skipped.
//!
//! Upstream: symfony/amazon-dynamo-db-lock Tests/Functional/Store/DynamoDbStoreTest.php

use std::sync::OnceLock;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_amazon_dynamo_db_lock::{ClientOrDsn, DynamoDbStore};

use crate::abstract_store_test_case as base;

const CLASS: &str =
    "Symfony\\Component\\Lock\\Bridge\\DynamoDb\\Tests\\Functional\\Store\\DynamoDbStoreTest";

/// `getenv('LOCK_DYNAMODB_DSN')`, `None` when it is unset or empty.
fn dsn() -> Option<String> {
    std::env::var("LOCK_DYNAMODB_DSN")
        .ok()
        .filter(|dsn| !dsn.is_empty())
}

/// `setUpBeforeClass()` (once) and `getStore()`; `None` to skip.
fn get_store() -> Option<DynamoDbStore> {
    static SET_UP: OnceLock<bool> = OnceLock::new();
    let Some(dsn) = dsn() else {
        eprintln!("skipped: DynamoDB server not found.");
        return None;
    };
    let store = || {
        DynamoDbStore::new(
            ClientOrDsn::Dsn(&dsn),
            &PhpArray::new(),
            None,
            DynamoDbStore::DEFAULT_INITIAL_TTL,
        )
        .unwrap()
    };
    SET_UP.get_or_init(|| {
        store().create_table().unwrap();
        true
    });
    Some(store())
}

#[test]
fn testSave() {
    if let Some(store) = get_store() {
        base::save(&store, CLASS);
    }
}

#[test]
fn testSaveWithDifferentResources() {
    if let Some(store) = get_store() {
        base::save_with_different_resources(&store, CLASS);
    }
}

#[test]
fn testSaveWithDifferentKeysOnSameResources() {
    if let Some(store) = get_store() {
        base::save_with_different_keys_on_same_resources(&store, CLASS);
    }
}

#[test]
fn testAnotherKeyCannotRefreshTheLock() {
    if let Some(store) = get_store() {
        base::another_key_cannot_refresh_the_lock(&store, CLASS);
    }
}

#[test]
fn testSaveTwice() {
    if let Some(store) = get_store() {
        base::save_twice(&store, CLASS);
    }
}

#[test]
fn testDeleteIsolated() {
    if let Some(store) = get_store() {
        base::delete_isolated(&store, CLASS);
    }
}
