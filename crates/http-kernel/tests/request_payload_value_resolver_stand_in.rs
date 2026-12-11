//! The `RequestPayloadValueResolver` stand-in (`services`): the service a
//! `FrameworkBundle` kernel with a serializer creates as
//! `argument_resolver.request_payload`. Not an upstream test.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::object::GenericObject;
use php_value::{Handle, PhpArray, Value};
use symfony_dependency_injection::ClassRegistry;
use symfony_event_dispatcher::Subscription;
use symfony_event_dispatcher::dependency_injection::subscriber_of;
use symfony_http_foundation::request::Request;
use symfony_http_kernel::controller_metadata::ArgumentMetadata;
use symfony_http_kernel::exception::instance_of;
use symfony_http_kernel::http_kernel::KernelEvents;
use symfony_http_kernel::services::{
    REQUEST_PAYLOAD_VALUE_RESOLVER, ValueResolverObject, register_classes,
};

const MAP_REQUEST_PAYLOAD: &str = "Symfony\\Component\\HttpKernel\\Attribute\\MapRequestPayload";

fn service() -> Value {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    registry
        .class(REQUEST_PAYLOAD_VALUE_RESOLVER)
        .and_then(|class| class.constructor.clone())
        .expect("a constructor")
        .call(&PhpArray::new())
        .unwrap()
}

fn argument(attributes: Vec<Value>) -> ArgumentMetadata {
    ArgumentMetadata::new(
        "dto",
        Some("App\\Dto"),
        false,
        false,
        Value::Null,
        false,
        attributes,
        "n/a",
    )
}

#[test]
fn it_leaves_arguments_without_a_payload_attribute_to_the_next_resolvers() {
    let resolver = ValueResolverObject::of(&service()).expect("a value resolver");
    let request = Handle::new(Request::create("/").unwrap());

    let values = resolver.resolve(&request, &argument(Vec::new())).unwrap();

    assert_eq!(0, values.len());
}

#[test]
fn it_refuses_a_mapped_payload_argument() {
    let resolver = ValueResolverObject::of(&service()).expect("a value resolver");
    let request = Handle::new(Request::create("/").unwrap());
    let attribute = Value::Object(Arc::new(GenericObject::new(
        MAP_REQUEST_PAYLOAD,
        PhpArray::new(),
    )));

    let error = resolver
        .resolve(&request, &argument(vec![attribute]))
        .unwrap_err();

    assert!(instance_of(&*error, "LogicException"));
    assert_eq!(
        format!(
            "{REQUEST_PAYLOAD_VALUE_RESOLVER} is not ported: the argument \"$dto\" cannot be resolved."
        ),
        error.to_string()
    );
}

#[test]
fn it_listens_to_the_controller_arguments_event() {
    let subscriber = subscriber_of(&service()).expect("an event subscriber");

    let events = subscriber.subscribed_events();

    assert_eq!(1, events.len());
    assert_eq!(KernelEvents::CONTROLLER_ARGUMENTS, events[0].0);
    assert!(matches!(
        events[0].1,
        Subscription::Prioritized("onKernelControllerArguments", -10100)
    ));
}
