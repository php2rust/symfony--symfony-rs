//! The classes of `ManagerRegistryTest`'s containers: `DummyManager`
//! (`Tests/Fixtures/DummyManager.php`) and the `ObjectManager` interface
//! it implements.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::service_object::ServiceObject;

/// `Doctrine\Persistence\ObjectManager`.
pub const OBJECT_MANAGER: &str = "Doctrine\\Persistence\\ObjectManager";

/// `Symfony\Bridge\Doctrine\Tests\Fixtures\DummyManager`.
pub const DUMMY_MANAGER: &str = "Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\DummyManager";

/// The methods of `ObjectManager`.
const OBJECT_MANAGER_METHODS: [&str; 13] = [
    "find",
    "persist",
    "remove",
    "clear",
    "detach",
    "refresh",
    "flush",
    "getRepository",
    "getClassMetadata",
    "getMetadataFactory",
    "initializeObject",
    "isUninitializedObject",
    "contains",
];

/// `new DummyManager()`: its public `$bar` is `null`.
pub fn dummy_manager() -> ServiceObject {
    ServiceObject::new(DUMMY_MANAGER)
        .implements(OBJECT_MANAGER)
        .with_property("bar", Value::Null)
}

/// The class registry of the containers.
pub fn registry() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    let mut interface = ClassMetadata::interface(OBJECT_MANAGER);
    let mut class = ClassMetadata::class(DUMMY_MANAGER)
        .with_interfaces(&[OBJECT_MANAGER])
        .with_constructor(|_| Ok(dummy_manager().into_value()))
        .with_method(MethodMetadata::public("merge"));
    for method in OBJECT_MANAGER_METHODS {
        interface = interface.with_method(MethodMetadata::public(method));
        class = class.with_method(MethodMetadata::public(method));
    }
    registry.add_class(interface).add_class(class);
    Arc::new(registry)
}
