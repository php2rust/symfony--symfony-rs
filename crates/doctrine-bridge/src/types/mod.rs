//! Port of the symfony/doctrine-bridge `Types` namespace: the DBAL types
//! of symfony/uid's uids and symfony/clock's date points.
//!
//! Upstream: none

pub mod abstract_uid_type;
pub mod date_point_type;
pub mod ulid_type;
pub mod uuid_type;

use std::sync::Arc;

pub use abstract_uid_type::{AbstractUidType, UidDbalType};
use date_point_type::{
    DATE_POINT_TYPE_CLASS, DAY_POINT_TYPE_CLASS, TIME_POINT_TYPE_CLASS, date_point_type,
    day_point_type, time_point_type,
};
use php2rust_doctrine_dbal::schema::TypeObject;
use php2rust_doctrine_dbal::types::Type;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};

/// The constructors of the bridge's types (`new UuidType()`, `new
/// UlidType()`, `new DatePointType()`, `new DayPointType()`, `new
/// TimePointType()`), whose services `DoctrineBundle` registers in the
/// DBAL type registry. A constructor gives a [`TypeObject`].
pub fn register_classes(registry: &mut ClassRegistry) {
    type Constructor = fn() -> Arc<dyn Type>;
    let types: [(&str, Constructor); 5] = [
        (uuid_type::CLASS, || Arc::new(uuid_type::UuidType)),
        (ulid_type::CLASS, || Arc::new(ulid_type::UlidType)),
        (DATE_POINT_TYPE_CLASS, || Arc::new(date_point_type())),
        (DAY_POINT_TYPE_CLASS, || Arc::new(day_point_type())),
        (TIME_POINT_TYPE_CLASS, || Arc::new(time_point_type())),
    ];
    for (class, new) in types {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(move |_| Ok(TypeObject::value(new())));
        registry.add_class(metadata);
    }
}
