//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\Compiler\DefaultMessageBusPassTest.php.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/Compiler/DefaultMessageBusPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::dependency_injection::compiler::DefaultMessageBusPass;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::exception::ErrorKind;
use symfony_dependency_injection::{ContainerBuilder, Reference};

use super::{none, reference, register};

const STD_CLASS: Option<&str> = Some("stdClass");

fn create_container(with_default_bus: bool) -> ContainerBuilder {
    // symfony/messenger is installed.
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::interface(
        "Symfony\\Component\\Messenger\\MessageBusInterface",
    ));
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    register(
        &mut container,
        "cache.messenger.restart_workers_signal",
        STD_CLASS,
    );
    register(&mut container, "notifier", STD_CLASS);
    register(
        &mut container,
        "notifier.failed_message_listener",
        STD_CLASS,
    );
    register(&mut container, "notifier.channel.chat", STD_CLASS)
        .set_arguments(php_array![reference("chatter.transports"), Value::Null]);
    register(&mut container, "notifier.channel.sms", STD_CLASS)
        .set_arguments(php_array![reference("texter.transports"), Value::Null]);

    if with_default_bus {
        register(&mut container, "messenger.bus.default", STD_CLASS)
            .add_tag("messenger.bus", none());
        container
            .set_alias("messenger.default_bus", "messenger.bus.default")
            .unwrap();
    }

    container
}

fn add_claim_check(container: &mut ContainerBuilder, pool_tag: PhpArray) {
    register(container, "app.claim_check_pool", STD_CLASS).add_tag("cache.pool", pool_tag);
    register(
        container,
        ".messenger.transport.async.claim_check_serializer",
        STD_CLASS,
    )
    .set_arguments(php_array![
        reference("messenger.default_serializer"),
        reference("app.claim_check_pool"),
        200_000
    ]);
}

#[test]
fn testTheWorkerRestartPoolIsRemovedWhenNoBusIsRegistered() {
    let mut container = create_container(false);

    DefaultMessageBusPass::new()
        .process(&mut container)
        .unwrap();

    assert!(!container.has_definition("cache.messenger.restart_workers_signal"));
}

#[test]
fn testTheSchedulerThrowsWhenNoBusIsRegistered() {
    let mut container = create_container(false);
    register(&mut container, "scheduler.event_listener", STD_CLASS);

    let error = DefaultMessageBusPass::new()
        .process(&mut container)
        .unwrap_err();

    assert!(error.is(&ErrorKind::Logic));
    assert_eq!(
        "Scheduler support cannot be enabled as the Messenger component is not enabled.",
        error.message()
    );
}

#[test]
fn testTheNotifierChannelsKeepTheirTransportWhenNoBusIsRegistered() {
    let mut container = create_container(false);
    container
        .set_parameter(".notifier.notification_on_failed_messages", true)
        .unwrap();

    DefaultMessageBusPass::new()
        .process(&mut container)
        .unwrap();

    let transports = container
        .get_definition("notifier.channel.chat")
        .unwrap()
        .argument(0)
        .unwrap();
    assert_eq!(
        "chatter.transports",
        Reference::from_value(&transports).unwrap().id()
    );
    assert!(
        !container
            .get_definition("notifier.failed_message_listener")
            .unwrap()
            .has_tag("kernel.event_subscriber")
    );
}

#[test]
fn testTheClaimCheckPoolNeedsADefaultLifetime() {
    let mut container = create_container(true);
    add_claim_check(&mut container, php_array!["name" => "app.claim_check_pool"]);

    let error = DefaultMessageBusPass::new()
        .process(&mut container)
        .unwrap_err();

    assert!(error.is(&ErrorKind::Logic));
    assert_eq!(
        "The cache pool \"app.claim_check_pool\" used by Messenger transport \"async\" for claim checks must define a \"default_lifetime\".",
        error.message()
    );
}

#[test]
fn testTheClaimCheckPoolPassesWithADefaultLifetime() {
    let mut container = create_container(true);
    add_claim_check(&mut container, php_array!["default_lifetime" => 604_800]);

    DefaultMessageBusPass::new()
        .process(&mut container)
        .unwrap();

    assert!(container.has_definition(".messenger.transport.async.claim_check_serializer"));
}
