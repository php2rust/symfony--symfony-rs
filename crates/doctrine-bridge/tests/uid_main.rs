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

use php2rs_rustfony_doctrine_bridge::types::abstract_uid_type::{self, AbstractUidType, UidClass};
use php2rs_rustfony_doctrine_bridge::types::{UidDbalType, ulid_type, uuid_type};
use php2rust_doctrine_dbal::types::{TypeArgument, add_type, has_type};

/// `CustomUuidIdType::class` (a test fixture).
const CUSTOM_UUID_ID_TYPE: &str = "Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\CustomUuidIdType";

/// `CustomUuidId::class` (a test fixture).
const CUSTOM_UUID_ID: &str = "Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\CustomUuidId";

#[path = "doctrine_test_helper.rs"]
mod doctrine_test_helper;
#[path = "validator/constraints/entity_exists_validator_test.rs"]
mod entity_exists_validator_test;
#[path = "form/types/entity_type_uid_test.rs"]
mod entity_type_uid_test;
#[path = "mocks.rs"]
#[expect(dead_code, reason = "these tests use only the registry stub")]
mod mocks;
#[path = "form/choice_list/orm_query_builder_loader_mock.rs"]
mod orm_query_builder_loader_mock;
#[path = "form/choice_list/orm_query_builder_loader_uid_test.rs"]
mod orm_query_builder_loader_uid_test;
mod property_info;

/// `DoctrineTestHelper::registerTypes($config, ['uuid' => UuidType::class,
/// 'ulid' => UlidType::class, CustomUuidIdType::class =>
/// CustomUuidIdType::class])`, before the fixtures register `uuid`.
/// `CustomUuidIdType` (`final class CustomUuidIdType extends
/// AbstractUidType`) is named by its class, over `CustomUuidId` (`final
/// class CustomUuidId extends Uuid`).
///
/// # Panics
///
/// If the registry refuses a type.
pub fn register_uid_types() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        abstract_uid_type::declare_subclass(CUSTOM_UUID_ID_TYPE);
        let custom = UidDbalType::new(AbstractUidType::new(
            CUSTOM_UUID_ID_TYPE,
            UidClass::UuidSubclass(CUSTOM_UUID_ID),
        ));
        for (name, r#type) in [
            ("uuid", uuid_type::uuid_type()),
            ("ulid", ulid_type::ulid_type()),
            (CUSTOM_UUID_ID_TYPE, custom),
        ] {
            if !has_type(name) {
                add_type(name, TypeArgument::Instance(Arc::new(r#type))).unwrap();
            }
        }
    });
}
