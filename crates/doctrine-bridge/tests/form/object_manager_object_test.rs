//! `instanceof` of an entity manager as a PHP object
//! (`ObjectManagerObject`): `$em instanceof EntityManager`,
//! `EntityManagerInterface` and `ObjectManager`, as PHP answers for an
//! `EntityManager`.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_rustfony_doctrine_bridge::form::values::{
    ENTITY_MANAGER, ENTITY_MANAGER_INTERFACE, OBJECT_MANAGER, ObjectManagerObject,
};
use php2rust_doctrine_persistence::ObjectManager;

use crate::doctrine_test_helper::create_test_entity_manager;

#[test]
fn an_entity_manager_is_an_instance_of_its_class_and_interfaces() {
    let manager: Arc<dyn ObjectManager> = create_test_entity_manager(None);
    let value = ObjectManagerObject::value(&manager);
    let object = value.as_object().unwrap();

    assert_eq!(object.class(), ENTITY_MANAGER);
    for class in [
        ENTITY_MANAGER,
        "\\Doctrine\\ORM\\EntityManager",
        "doctrine\\orm\\entitymanager",
        ENTITY_MANAGER_INTERFACE,
        OBJECT_MANAGER,
    ] {
        assert!(object.instance_of(class), "{class}");
    }
    assert!(!object.instance_of("Doctrine\\ORM\\EntityRepository"));
}
