//! The constructors of the normalizer service.
//!
//! Upstream: none

use php_value::PhpArray;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_scheduler::dependency_injection::services::register_classes;
use symfony_scheduler::messenger::SchedulerTriggerNormalizer;
use symfony_serializer::component_object::ComponentObject;

#[test]
fn the_normalizer_is_a_service() {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    let class = SchedulerTriggerNormalizer::CLASS;
    let constructor = registry.class(class).unwrap().constructor.clone().unwrap();
    let normalizer = constructor.call(&PhpArray::new()).unwrap();
    let component = ComponentObject::of(&normalizer).unwrap();
    assert_eq!(component.debug_type(), class);
    assert!(component.as_denormalizer().is_some());
}
