//! `NotifierHandler` as a service.
//!
//! Upstream: none

use std::sync::Arc;

use monolog::Level;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_monolog_bridge::dependency_injection::{handler_of, register_classes};
use php2rs_rustfony_monolog_bridge::handler::notifier_handler::CLASS;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::service_locator::ServiceLocator;

use crate::record_factory::create_level;

fn construct(class: &str, arguments: &PhpArray) -> Result<Value> {
    let mut registry = ClassRegistry::new();
    symfony_notifier::dependency_injection::register_classes(&mut registry);
    register_classes(&mut registry);
    let constructor = registry.class(class).unwrap().constructor.clone().unwrap();
    constructor.call(arguments)
}

#[test]
fn the_handler_takes_the_notifier_service() {
    let channels = ServiceLocator::new(Vec::new()).into_value();
    let notifier = construct(
        "Symfony\\Component\\Notifier\\Notifier",
        &php_array![channels],
    )
    .unwrap();

    let handler = construct(CLASS, &php_array![notifier.clone()]).unwrap();
    let debug = construct(CLASS, &php_array![notifier, "debug"]).unwrap();

    let is_handling = |handler: &Value, level: Level| {
        let record = create_level(level);
        handler_of(handler).unwrap().is_handling(&record)
    };
    assert!(is_handling(&handler, Level::Error));
    assert!(!is_handling(&handler, Level::Warning));
    assert!(is_handling(&debug, Level::Warning));
    let object = handler.as_object().map(Arc::clone).unwrap();
    assert!(object.instance_of("Monolog\\Handler\\HandlerInterface"));
}

#[test]
fn a_wrong_notifier_is_a_type_error() {
    let error = construct(CLASS, &php_array!["notifier"]).unwrap_err();

    assert_eq!("TypeError", error.class());
}
