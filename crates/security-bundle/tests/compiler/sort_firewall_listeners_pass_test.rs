//! Port of Symfony\Bundle\SecurityBundle\Tests\DependencyInjection\Compiler\SortFirewallListenersPassTest.php.
//!
//! The fixture listeners are in the class registry, their static
//! `getPriority()` with its return value.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/Compiler/SortFirewallListenersPassTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference};
use symfony_security_bundle::dependency_injection::compiler::SortFirewallListenersPass;

const FIREWALL_LISTENER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Firewall\\FirewallListenerInterface";
const NS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\DependencyInjection\\Compiler\\";

/// A fixture listener class whose `getPriority()` returns `priority`.
fn listener(name: &str, priority: i64) -> ClassMetadata {
    ClassMetadata::class(&format!("{NS}{name}"))
        .with_interfaces(&[FIREWALL_LISTENER_INTERFACE])
        .with_method(
            MethodMetadata::public("getPriority")
                .with_static(true)
                .with_return_type("int")
                .with_returns(Value::Int(priority)),
        )
}

#[test]
fn testSortFirewallListeners() {
    let mut registry = ClassRegistry::new();
    let mut interface = ClassMetadata::interface(FIREWALL_LISTENER_INTERFACE);
    interface
        .methods
        .push(MethodMetadata::public("getPriority").with_static(true));
    registry.add_class(interface);
    registry.add_class(listener("FirewallListenerPriorityMinus1", -1));
    registry.add_class(listener("FirewallListenerPriority1", 1));
    registry.add_class(listener("FirewallListenerPriority2", 2));
    registry.add_class(ClassMetadata::class("stdClass"));
    registry.add_class(ClassMetadata::class(
        "Symfony\\Bundle\\SecurityBundle\\Security\\FirewallContext",
    ));
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
        .set_parameter("security.firewalls", php_array!["main"])
        .unwrap();

    container
        .register(
            "listener_priority_minus1",
            Some(&format!("{NS}FirewallListenerPriorityMinus1")),
        )
        .unwrap();
    container
        .register(
            "listener_priority_1",
            Some(&format!("{NS}FirewallListenerPriority1")),
        )
        .unwrap();
    container
        .register(
            "listener_priority_2",
            Some(&format!("{NS}FirewallListenerPriority2")),
        )
        .unwrap();
    container
        .register("listener_interface_not_implemented", Some("stdClass"))
        .unwrap();

    let firewall_context = container
        .register(
            "security.firewall.map.context.main",
            Some("Symfony\\Bundle\\SecurityBundle\\Security\\FirewallContext"),
        )
        .unwrap();
    firewall_context.add_tag("security.firewall_map_context", PhpArray::new());

    let reference = |id: &str| Value::from(Reference::new(id));
    let listeners = IteratorArgument::new(PhpArray::list([
        reference("listener_priority_minus1"),
        reference("listener_priority_1"),
        reference("listener_priority_2"),
        reference("listener_interface_not_implemented"),
    ]));
    firewall_context.set_argument(0, Value::from(listeners));

    SortFirewallListenersPass::new()
        .process(&mut container)
        .unwrap();

    let sorted_listeners =
        IteratorArgument::from_value(&firewall_context.argument(0).unwrap()).unwrap();
    let ids: Vec<String> = sorted_listeners
        .values()
        .values()
        .map(|v| Reference::from_value(v).unwrap().id().to_owned())
        .collect();
    assert_eq!(
        vec![
            "listener_priority_2",
            "listener_priority_1",
            "listener_interface_not_implemented",
            "listener_priority_minus1",
        ],
        ids
    );
}
