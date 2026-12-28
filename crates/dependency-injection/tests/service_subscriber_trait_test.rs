//! Replays `data/service_subscriber_trait.json`
//! (`oracle/recorders/di_service_subscriber_trait.php`, `scripts/record.sh
//! di-service-subscriber-trait`): `getSubscribedServices()` of classes
//! that use the deprecated `ServiceSubscriberTrait`, and its
//! `LogicException` messages. The classes are the recorder's, as class
//! metadata.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_dependency_injection::attribute::target;
use php2rs_rustfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassKind, ClassMetadata, ClassRegistry, MethodMetadata, PropertyMetadata,
};
use php2rs_rustfony_dependency_injection::compiler::SUBSCRIBED_SERVICE;
use php2rs_rustfony_dependency_injection::service_methods_subscriber::subscribed_services;
use php2rs_rustfony_dependency_injection::service_subscriber::SERVICE_SUBSCRIBER_TRAIT;
use rstest::{fixture, rstest};
use serde_json::Value as Json;

const SUBSCRIBER: &str = "Symfony\\Contracts\\Service\\ServiceSubscriberInterface";

/// The recorded results.
#[fixture]
#[once]
fn recorded() -> Json {
    serde_json::from_str(include_str!("data/service_subscriber_trait.json")).unwrap()
}

/// `#[SubscribedService(...)]` with these arguments.
fn subscribed(arguments: PhpArray) -> AttributeMetadata {
    AttributeMetadata {
        class: SUBSCRIBED_SERVICE.to_owned(),
        arguments,
    }
}

/// A public method with `#[SubscribedService(...)]`.
fn method(name: &str, return_type: Option<&str>, arguments: PhpArray) -> MethodMetadata {
    let mut method = MethodMetadata::public(name);
    method.return_type = return_type.map(str::to_owned);
    method.attributes.push(subscribed(arguments));
    method
}

/// A class that uses the trait.
fn subscriber(name: &str) -> ClassMetadata {
    let mut class = ClassMetadata::class(name).with_interfaces(&[SUBSCRIBER]);
    class.traits.push(SERVICE_SUBSCRIBER_TRAIT.to_owned());
    class
}

/// The recorder's classes.
#[fixture]
#[once]
fn registry() -> ClassRegistry {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata {
        kind: ClassKind::Trait,
        ..ClassMetadata::class(SERVICE_SUBSCRIBER_TRAIT)
    });
    registry.add_class(
        subscriber("TraitParent")
            .with_method(method("first", Some("stdClass"), PhpArray::new()))
            .with_method(MethodMetadata::public("notSubscribed").with_return_type("stdClass")),
    );

    let mut nullable = PhpArray::new();
    nullable.insert("nullable", Value::Bool(true));
    let named = PhpArray::list([Value::from("custom_key"), Value::from("Some\\Type")]);
    let mut with_attribute = PhpArray::new();
    with_attribute.insert("attributes", target::new(Some("githubApi")));
    registry.add_class(
        subscriber("TraitChild")
            .with_parent("TraitParent")
            .with_property(PropertyMetadata {
                name: "property".to_owned(),
                type_: Some("?stdClass".to_owned()),
                attributes: vec![subscribed(nullable)],
                default: Some(Value::Null),
                ..PropertyMetadata::default()
            })
            .with_method(method(
                "optional",
                Some("?DateTimeInterface"),
                PhpArray::new(),
            ))
            .with_method(method("named", Some("stdClass"), named))
            .with_method(method("withAttribute", Some("stdClass"), with_attribute))
            .with_method(method(
                "union",
                Some("stdClass|DateTimeInterface|null"),
                PhpArray::new(),
            )),
    );
    registry.add_class(
        subscriber("StaticMethodSubscriber")
            .with_method(method("method", Some("stdClass"), PhpArray::new()).with_static(true)),
    );
    registry.add_class(subscriber("NoReturnTypeSubscriber").with_method(method(
        "method",
        None,
        PhpArray::new(),
    )));
    registry
}

#[rstest]
#[case::parent("TraitParent", "parent")]
#[case::child("TraitChild", "child")]
fn trait_gives_the_services_php_gives(
    registry: &ClassRegistry,
    recorded: &Json,
    #[case] class: &str,
    #[case] key: &str,
) {
    let services = subscribed_services(registry, class).unwrap().unwrap();
    assert_eq!(
        serialize(&Value::Array(services)).to_string_lossy(),
        recorded[key].as_str().unwrap()
    );
}

#[rstest]
#[case::static_method("StaticMethodSubscriber", "static_method")]
#[case::no_return_type("NoReturnTypeSubscriber", "no_return_type")]
fn trait_refuses_what_php_refuses(
    registry: &ClassRegistry,
    recorded: &Json,
    #[case] class: &str,
    #[case] key: &str,
) {
    let error = subscribed_services(registry, class).unwrap().unwrap_err();
    assert_eq!(error.message(), recorded[key].as_str().unwrap());
}
