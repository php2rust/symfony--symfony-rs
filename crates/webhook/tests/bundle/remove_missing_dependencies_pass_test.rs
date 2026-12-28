//! Port of `Tests/DependencyInjection/RemoveMissingDependenciesPassTest.php`.
//!
//! Upstream: symfony/webhook Tests/DependencyInjection/RemoveMissingDependenciesPassTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_webhook::bundle::WebhookBundle;
use php2rs_rustfony_webhook::dependency_injection::RemoveMissingDependenciesPass;
use symfony_bundle_test::{load, reference_id};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface as _,
    RemoveMissingDependenciesPass as ContainerRemoveMissingDependenciesPass,
};
use symfony_dependency_injection::{ContainerBuilder, Definition};

use super::webhook_bundle_test::registry;

/// `createContainer($config)` with the services `ids`, after the two
/// passes.
fn processed(config: PhpArray, ids: &[&str]) -> ContainerBuilder {
    let container =
        symfony_bundle_test::container(&registry(), &PhpArray::new()).expect("a container");
    let mut container =
        load(&WebhookBundle::bundle(), &[Value::Array(config)], container).expect("the extension");
    for id in ids {
        container.register(id, None).expect("a definition");
    }
    ContainerRemoveMissingDependenciesPass
        .process(&mut container)
        .expect("the container's pass");
    RemoveMissingDependenciesPass
        .process(&mut container)
        .expect("the webhook pass");
    container
}

#[track_caller]
fn definition(container: &ContainerBuilder, id: &str) -> Definition {
    container.get_definition(id).expect("a definition")
}

#[track_caller]
fn first_reference(container: &ContainerBuilder, id: &str) -> String {
    reference_id(&definition(container, id).argument(0).expect("an argument"))
}

/// The definition has no argument, this error and the tag
/// `container.error`.
#[track_caller]
fn assert_error(definition: &Definition, message: &str) {
    assert_eq!(PhpArray::new(), definition.arguments());
    assert!(
        definition.errors()[0].contains(message),
        "{:?}",
        definition.errors()
    );
    assert_eq!(
        php_array![PhpArray::new()],
        definition.tag("container.error")
    );
}

fn no_private_network() -> PhpArray {
    php_array!["no_private_network" => true]
}

#[test]
fn testThePayloadIsSerializedWithTheSerializerWhenItExists() {
    let container = processed(PhpArray::new(), &["serializer"]);

    assert_eq!(
        "webhook.payload_serializer.serializer",
        first_reference(&container, "webhook.body_configurator.json")
    );
    assert!(container.has_definition("webhook.payload_serializer.serializer"));
}

#[test]
fn testThePayloadIsSerializedWithJsonEncodeWhenTheSerializerIsMissing() {
    let container = processed(PhpArray::new(), &[]);

    assert_eq!(
        "webhook.payload_serializer.json",
        first_reference(&container, "webhook.body_configurator.json")
    );
    assert!(!container.has_definition("webhook.payload_serializer.serializer"));
}

#[test]
fn testTheTransportIsKeptWhenTheHttpClientExists() {
    let container = processed(PhpArray::new(), &["http_client"]);

    assert!(!definition(&container, "webhook.transport").has_errors());
    assert_eq!(
        "http_client",
        first_reference(&container, "webhook.transport")
    );
}

#[test]
fn testTheTransportReportsAnErrorWhenTheHttpClientIsMissing() {
    let container = processed(PhpArray::new(), &[]);

    assert_error(
        &definition(&container, "webhook.transport"),
        "You cannot use the \"webhook transport\" service",
    );
}

#[test]
fn testTheTraceableTransportIsKeptInTestsWhenTheHttpClientExists() {
    let container = processed(PhpArray::new(), &["http_client", "test.service_container"]);

    assert!(container.has_definition("webhook.transport.traceable"));
}

#[test]
fn testTheTraceableTransportIsDroppedWhenTheHttpClientIsMissing() {
    let container = processed(PhpArray::new(), &["test.service_container"]);

    assert!(!container.has_definition("webhook.transport.traceable"));
    assert!(definition(&container, "webhook.transport").has_errors());
}

#[test]
fn testTheWrappingHttpClientIsDroppedWhenTheClientItWrapsIsMissing() {
    let container = processed(no_private_network(), &[]);

    assert!(!container.has_definition("webhook.http_client"));
    assert!(definition(&container, "webhook.transport").has_errors());
}

#[test]
fn testTheWrappingHttpClientIsKeptWhenTheClientItWrapsExists() {
    let container = processed(no_private_network(), &["http_client"]);

    assert!(container.has_definition("webhook.http_client"));
    assert!(!definition(&container, "webhook.transport").has_errors());
}

#[test]
fn testTheControllerIsKeptWhenTheMessageBusExists() {
    let container = processed(PhpArray::new(), &["messenger.default_bus"]);

    assert!(!definition(&container, "webhook.controller").has_errors());
}

#[test]
fn testTheControllerReportsAnErrorWhenTheMessageBusIsMissing() {
    let container = processed(PhpArray::new(), &[]);

    assert_error(
        &definition(&container, "webhook.controller"),
        "You cannot use the \"webhook controller\" service",
    );
}

#[test]
fn testNothingHappensWhenTheBundleIsDisabled() {
    let container = processed(php_array!["enabled" => false], &[]);

    assert!(!container.has_definition("webhook.transport"));
}
