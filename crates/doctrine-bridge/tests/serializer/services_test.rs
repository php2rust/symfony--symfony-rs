//! The constructors of the normalizer service.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_doctrine_bridge::serializer::normalizer::CollectionDenormalizer;
use php2rs_rustfony_doctrine_bridge::serializer::register_classes;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_serializer::component_object::ComponentObject;

#[test]
fn the_normalizer_is_a_service() {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    let class = CollectionDenormalizer::CLASS;
    let constructor = registry.class(class).unwrap().constructor.clone().unwrap();
    let normalizer = constructor.call(&PhpArray::new()).unwrap();
    let component = ComponentObject::of(&normalizer).unwrap();
    assert_eq!(component.debug_type(), class);
    assert!(component.as_denormalizer().is_some());
}
