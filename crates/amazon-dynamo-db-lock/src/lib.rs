//! Rust port of `symfony/amazon-dynamo-db-lock`: the Amazon `DynamoDB` store
//! of symfony/lock.
//!
//! Upstream: none

pub mod store;

pub use crate::store::dynamo_db_store::{ClientOrDsn, DynamoDbStore};
