//! The validator reads the private, typed properties of an entity, which
//! keeps them itself, and the Doctrine initializer takes every object.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo, Visibility};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_doctrine_bridge::manager_registry::{ManagerContainer, ManagerRegistry};
use php2rs_rustfony_doctrine_bridge::validator::DoctrineInitializer;
use php2rust_doctrine_orm::entity_manager::EntityManager;
use php2rust_doctrine_persistence::{ManagerRegistryState, Service};
use symfony_type_info::class_table;
use symfony_validator::Error;
use symfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
use symfony_validator::mapping::class_metadata::ClassMetadata;
use symfony_validator::mapping::loader::LoaderInterface;
use symfony_validator::object_initializer_interface::ObjectInitializerInterface;
use symfony_validator::validation::create_validator_builder;
use symfony_validator::validator::ValidatorInterface;

use crate::doctrine_test_helper::{FIXTURES, create_test_entity_manager, fixture};

/// `#[Assert\NotBlank] private ?string $groupName;`
struct GroupNameNotBlank;

impl LoaderInterface for GroupNameNotBlank {
    fn load_class_metadata(&self, metadata: &mut ClassMetadata) -> Result<bool, Error> {
        let not_blank = NotBlank::new(NotBlankOptions::default());
        metadata.add_property_constraint("groupName", Arc::new(not_blank))?;
        Ok(true)
    }
}

fn violations(entity: Object) -> usize {
    let mut builder = create_validator_builder();
    builder.add_loader(Arc::new(GroupNameNotBlank));
    builder
        .get_validator()
        .validate(&Value::Object(entity), None, None)
        .unwrap()
        .iter()
        .count()
}

#[test]
fn a_typed_property_of_an_entity_is_validated() {
    let class = format!("{FIXTURES}GroupableEntity");
    if class_table::get(&class).is_none() {
        let mut property = PropertyInfo::new("groupName")
            .visibility(Visibility::Private)
            .typed("?string");
        class.clone_into(&mut property.class);
        class_table::declare_class(ClassInfo::new(class.as_str()).property(property));
    }

    let named = fixture("GroupableEntity", &[("groupName", Value::from("Group"))]);
    assert_eq!(0, violations(named));
    let blank = fixture("GroupableEntity", &[("groupName", Value::from(""))]);
    assert_eq!(1, violations(blank));
    // an uninitialized typed property reads as null
    assert_eq!(1, violations(fixture("GroupableEntity", &[])));
}

/// A container with one entity manager.
struct Container(Arc<EntityManager>);

impl ManagerContainer for Container {
    fn get(&self, _: &str) -> Result<Service, Thrown> {
        Ok(Service::Manager(self.0.clone()))
    }

    fn initialized(&self, _: &str) -> bool {
        true
    }

    fn reset(&self, _: &str) -> Result<(), Thrown> {
        Ok(())
    }
}

/// An object whose class the reflection does not know, as a form is.
#[derive(Debug)]
struct Undeclared;

impl PhpObject for Undeclared {
    fn class(&self) -> &'static str {
        "App\\Undeclared"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

#[test]
fn the_initializer_leaves_an_object_that_is_no_entity() {
    let service = || vec![("default".to_owned(), "default".to_owned())];
    let state = ManagerRegistryState::new(
        "ORM",
        service(),
        service(),
        "default",
        "default",
        Some("Doctrine\\Persistence\\Proxy".to_owned()),
    );
    let container = Container(create_test_entity_manager(None));
    let registry = ManagerRegistry::new(state, Arc::new(container));
    let object: Object = Arc::new(Undeclared);
    DoctrineInitializer::new(Arc::new(registry))
        .initialize(&object)
        .unwrap();
}
