//! The Doctrine DBAL types of the bridge: `uuid` ([`uuid_type::UuidType`])
//! and `ulid` ([`ulid_type::UlidType`]), over [`abstract_uid_type`], and
//! their constructors for the container ([`register_classes`]).
//!
//! The date point types (`DatePointType`, `DayPointType`,
//! `TimePointType`) are not ported: symfony/clock's `DatePoint` has no
//! PHP object form the DBAL port's date types read.
//!
//! Upstream: none

pub mod abstract_uid_type;
pub mod ulid_type;
pub mod uuid_type;

use std::sync::Arc;

use php2rust_doctrine_dbal::schema::TypeObject;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};

/// The constructors of the bridge's types (`new UuidType()`, `new
/// UlidType()`), whose services `DoctrineBundle` registers in the DBAL
/// type registry. A constructor gives a [`TypeObject`].
pub fn register_classes(registry: &mut ClassRegistry) {
    for class in [uuid_type::CLASS, ulid_type::CLASS] {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(move |_| {
                Ok(if class == uuid_type::CLASS {
                    TypeObject::value(Arc::new(uuid_type::UuidType))
                } else {
                    TypeObject::value(Arc::new(ulid_type::UlidType))
                })
            });
        registry.add_class(metadata);
    }
}
