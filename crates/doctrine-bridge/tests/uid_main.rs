//! Tests of symfony-doctrine-bridge that need the bridge's `uuid` and
//! `ulid` DBAL types. The type registry is process-wide and the other
//! test binary keeps `uuid` as `GuidType` (what upstream's `tearDown()`
//! leaves registered), so these tests run in their own binary, which
//! registers `UuidType` and `UlidType` first, as their `setUp()` does.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

use std::sync::{Arc, Once};

use php2rust_doctrine_dbal::types::{TypeArgument, add_type, has_type};
use symfony_doctrine_bridge::types::{ulid_type, uuid_type};

#[path = "doctrine_test_helper.rs"]
mod doctrine_test_helper;
#[path = "form/types/entity_type_uid_test.rs"]
mod entity_type_uid_test;
#[path = "mocks.rs"]
#[expect(dead_code, reason = "these tests use only the registry stub")]
mod mocks;

/// `DoctrineTestHelper::registerTypes($config, ['uuid' => UuidType::class,
/// 'ulid' => UlidType::class])`, before the fixtures register `uuid`.
///
/// # Panics
///
/// If the registry refuses a type.
pub fn register_uid_types() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        for (name, r#type) in [
            ("uuid", uuid_type::uuid_type()),
            ("ulid", ulid_type::ulid_type()),
        ] {
            if !has_type(name) {
                add_type(name, TypeArgument::Instance(Arc::new(r#type))).unwrap();
            }
        }
    });
}
