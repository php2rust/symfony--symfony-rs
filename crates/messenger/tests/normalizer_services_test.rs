//! The constructors of the normalizer services.
//!
//! Upstream: none

use php_value::PhpArray;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_messenger::dependency_injection::services::register_classes;
use symfony_messenger::transport::serialization::normalizer::{
    FlattenExceptionNormalizer, MessageStampNormalizer,
};
use symfony_serializer::component_object::ComponentObject;

#[test]
fn the_normalizers_are_services() {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    for class in [
        FlattenExceptionNormalizer::CLASS,
        MessageStampNormalizer::CLASS,
    ] {
        let constructor = registry.class(class).unwrap().constructor.clone().unwrap();
        let normalizer = constructor.call(&PhpArray::new()).unwrap();
        let component = ComponentObject::of(&normalizer).unwrap();
        assert_eq!(component.debug_type(), class);
        assert!(component.as_denormalizer().is_some());
    }
}
