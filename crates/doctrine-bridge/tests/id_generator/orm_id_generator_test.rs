//! The uid generators as the ORM's id generators: `new UlidGenerator()`
//! for `#[CustomIdGenerator(class: UlidGenerator::class)]`, and the
//! container's `doctrine.ulid_generator` / `doctrine.uuid_generator`
//! services over `ulid.factory` / `uuid.factory`, which are
//! `instanceof AbstractIdGenerator` and generate uid objects.
//!
//! Upstream: none (the behaviour of symfony/doctrine-bridge
//! IdGenerator/UlidGenerator.php and IdGenerator/UuidGenerator.php under
//! doctrine/orm's `AbstractIdGenerator`)

use std::sync::Arc;

use php_value::{PhpArray, Value};
use php2rust_doctrine_orm::entity_manager::EntityManager;
use php2rust_doctrine_orm::id::{IdGenerator, new_custom_generator};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_doctrine_bridge::id_generator::{
    register, register_classes, ulid_generator, uuid_generator,
};
use symfony_uid::factory::{ULID_FACTORY, UUID_FACTORY};
use symfony_uid::value::{Uid, UidValue};

use crate::doctrine_test_helper::create_test_entity_manager;

fn construct(registry: &ClassRegistry, class: &str, arguments: &PhpArray) -> Value {
    registry
        .class(class)
        .unwrap()
        .constructor
        .as_ref()
        .unwrap()
        .call(arguments)
        .unwrap()
}

fn em() -> Arc<EntityManager> {
    create_test_entity_manager(None)
}

#[test]
fn new_generator_classes_generate_uid_objects() {
    register();
    let em = em();

    let generator = new_custom_generator(ulid_generator::CLASS).unwrap();
    let value = generator.generate_id(&*em, None).unwrap();
    assert!(matches!(UidValue::of(&value), Some(Uid::Ulid(_))));
    assert_eq!(
        value.as_object().unwrap().class(),
        "Symfony\\Component\\Uid\\Ulid"
    );
    assert!(!generator.is_post_insert_generator());

    let generator = new_custom_generator(&format!("\\{}", uuid_generator::CLASS)).unwrap();
    let value = generator.generate_id(&*em, None).unwrap();
    assert!(matches!(UidValue::of(&value), Some(Uid::Uuid(_))));
}

#[test]
fn container_services_are_id_generator_objects() {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    let em = em();

    let factory = construct(&registry, ULID_FACTORY, &PhpArray::new());
    assert_eq!(factory.as_object().unwrap().class(), ULID_FACTORY);
    let service = construct(
        &registry,
        ulid_generator::CLASS,
        &PhpArray::list([factory]),
    );
    let object = service.as_object().unwrap();
    assert_eq!(object.class(), ulid_generator::CLASS);
    assert!(object.instance_of("Doctrine\\ORM\\Id\\AbstractIdGenerator"));
    let generator = IdGenerator::from_service(&service).unwrap();
    assert_eq!(generator.class_name(), ulid_generator::CLASS);
    let value = generator
        .custom_instance()
        .unwrap()
        .generate_id(&*em, None)
        .unwrap();
    assert!(matches!(UidValue::of(&value), Some(Uid::Ulid(_))));

    // framework.uid: default_uuid_version 4.
    let factory = construct(
        &registry,
        UUID_FACTORY,
        &PhpArray::list([
            Value::Int(4),
            Value::Int(7),
            Value::Int(5),
            Value::from("Symfony\\Component\\Uid\\UuidV4"),
            Value::Null,
            Value::Null,
        ]),
    );
    let service = construct(
        &registry,
        uuid_generator::CLASS,
        &PhpArray::list([factory]),
    );
    let generator = IdGenerator::from_service(&service).unwrap();
    let value = generator
        .custom_instance()
        .unwrap()
        .generate_id(&*em, None)
        .unwrap();
    assert_eq!(
        value.as_object().unwrap().class(),
        "Symfony\\Component\\Uid\\UuidV4"
    );

    // new UuidGenerator() without a factory.
    let service = construct(&registry, uuid_generator::CLASS, &PhpArray::new());
    assert!(IdGenerator::from_service(&service).is_some());
}

#[test]
fn a_generator_service_takes_only_its_factory() {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    let error = registry
        .class(ulid_generator::CLASS)
        .unwrap()
        .constructor
        .as_ref()
        .unwrap()
        .call(&PhpArray::list([Value::from("ulid.factory")]))
        .unwrap_err();
    assert_eq!(
        error.message(),
        "Symfony\\Bridge\\Doctrine\\IdGenerator\\UlidGenerator::__construct(): Argument #1 ($factory) must be of type ?Symfony\\Component\\Uid\\Factory\\UlidFactory, string given"
    );
}
