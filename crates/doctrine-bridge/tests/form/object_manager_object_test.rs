//! `instanceof` of an entity manager as a PHP object
//! (`ObjectManagerObject`): `$em instanceof EntityManager`,
//! `EntityManagerInterface` and `ObjectManager`, as PHP answers for an
//! `EntityManager`.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_doctrine_bridge::form::values::{
    ENTITY_MANAGER, ENTITY_MANAGER_INTERFACE, OBJECT_MANAGER, ObjectManagerObject,
};
use php2rust_doctrine_orm::object::{method, register_method};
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

/// A container, a template and an expression call a method by its name:
/// it is the one that the application declares for the class.
#[test]
fn a_declared_method_can_be_called_by_name() {
    register_method(
        ENTITY_MANAGER,
        "getFilters",
        method(|this, call| Ok(Value::from(php_array![this.class(), call.argument(0)]))),
    );
    let manager: Arc<dyn ObjectManager> = create_test_entity_manager(None);
    let value = ObjectManagerObject::value(&manager);
    let object = value.as_object().unwrap();

    assert_eq!(object.methods(), ["getFilters"]);
    let result = object.call_method("getfilters", &[Value::from(1)]);
    let expected = Value::from(php_array![ENTITY_MANAGER, 1]);
    assert!(result.unwrap().unwrap().identical(&expected));
    assert!(object.call_method("nothing", &[]).is_none());
}
