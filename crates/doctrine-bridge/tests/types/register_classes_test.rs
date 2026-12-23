//! `types::register_classes()`: a container creates each of the bridge's
//! types as a DBAL type, which `DoctrineBundle` registers in the DBAL type
//! registry.
//!
//! Upstream: none

use php_value::PhpArray;
use php2rust_doctrine_dbal::schema::TypeObject;
use rstest::rstest;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_doctrine_bridge::types::register_classes;

#[rstest]
#[case::uuid("Symfony\\Bridge\\Doctrine\\Types\\UuidType")]
#[case::ulid("Symfony\\Bridge\\Doctrine\\Types\\UlidType")]
#[case::date_point("Symfony\\Bridge\\Doctrine\\Types\\DatePointType")]
#[case::day_point("Symfony\\Bridge\\Doctrine\\Types\\DayPointType")]
#[case::time_point("Symfony\\Bridge\\Doctrine\\Types\\TimePointType")]
fn a_container_creates_the_type(#[case] class: &str) {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    let metadata = registry.class(class).unwrap();
    let value = metadata
        .constructor
        .as_ref()
        .unwrap()
        .call(&PhpArray::new())
        .unwrap();

    assert_eq!(class, TypeObject::of(&value).unwrap().class());
}
