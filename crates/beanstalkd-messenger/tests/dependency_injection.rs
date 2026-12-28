//! The transport factory as `MessengerBundle`'s container makes it.
//! Not upstream's: PHP's container runs `new $class(...$arguments)`.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::PhpArray;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_messenger::dependency_injection::services::transport_factory_of;

#[test]
fn the_container_makes_the_transport_factory() {
    let mut registry = ClassRegistry::new();
    php2rs_rustfony_beanstalkd_messenger::dependency_injection::register_classes(&mut registry);
    let class = registry
        .class("Symfony\\Component\\Messenger\\Bridge\\Beanstalkd\\Transport\\BeanstalkdTransportFactory")
        .expect("the class");
    let constructor = class.constructor.as_ref().expect("the constructor");
    let factory = constructor.call(&PhpArray::new()).expect("the service");
    let factory = transport_factory_of(&factory).expect("a transport factory");
    assert!(factory.supports("beanstalkd://localhost", &PhpArray::new()));
    assert!(!factory.supports("other://localhost", &PhpArray::new()));
}
