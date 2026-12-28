//! Port of Symfony\Bundle\SecurityBundle\Tests\DependencyInjection\Compiler\SortFirewallListenersPassTest.php.
//!
//! The fixture listeners are in the class registry, their static
//! `getPriority()` with its return value.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/Compiler/SortFirewallListenersPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::dependency_injection::compiler::SortFirewallListenersPass;
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata,
};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, DecoratorServicePass, ResolveReferencesToAliasesPass,
};
use symfony_dependency_injection::{ContainerBuilder, InvalidBehavior, Reference};

use crate::definitions::{id, values};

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

const ACCESS_LISTENER: &str = "Symfony\\Component\\Security\\Http\\Firewall\\AccessListener";
const LOGOUT_LISTENER: &str = "Symfony\\Component\\Security\\Http\\Firewall\\LogoutListener";

/// A fixture listener class with `#[FirewallListenerOrder]`.
fn ordered(name: &str, priority: i64, order: PhpArray) -> ClassMetadata {
    let mut class = listener(name, priority);
    class.attributes.push(AttributeMetadata {
        class: "Symfony\\Component\\Security\\Http\\Attribute\\FirewallListenerOrder".to_owned(),
        arguments: order,
    });
    class
}

/// The classes of the test's listeners.
fn registry() -> ClassRegistry {
    let mut registry = ClassRegistry::new();
    let mut interface = ClassMetadata::interface(FIREWALL_LISTENER_INTERFACE);
    interface
        .methods
        .push(MethodMetadata::public("getPriority").with_static(true));
    registry.add_class(interface);
    for (class, priority) in [(ACCESS_LISTENER, -255), (LOGOUT_LISTENER, -127)] {
        let mut metadata = listener("", priority);
        class.clone_into(&mut metadata.name);
        for method in &mut metadata.methods {
            method.returns = Some(Value::Int(priority));
        }
        registry.add_class(metadata);
    }
    registry.add_class(listener("ListenerA", 0));
    registry.add_class(listener("ListenerC", 0));
    registry.add_class(listener("FirewallListenerPriority2", 2));
    registry.add_class(ordered(
        "ListenerBeforeA",
        0,
        php_array!["before" => format!("{NS}ListenerA")],
    ));
    registry.add_class(ordered(
        "ListenerBeforeServiceA",
        0,
        php_array!["before" => "a"],
    ));
    registry.add_class(ordered(
        "ListenerBeforeAliasOfA",
        0,
        php_array!["before" => "app.a"],
    ));
    registry.add_class(ordered(
        "ListenerPriority1BeforePriority2",
        1,
        php_array!["before" => format!("{NS}FirewallListenerPriority2")],
    ));
    registry.add_class(ordered(
        "ListenerBetweenLogoutAndAccess",
        -191,
        php_array!["before" => ACCESS_LISTENER, "after" => LOGOUT_LISTENER],
    ));
    registry.add_class(ordered(
        "ListenerAfterLogout",
        0,
        php_array!["after" => LOGOUT_LISTENER],
    ));
    registry.add_class(ordered(
        "ListenerAtLogoutPriorityAfterLogout",
        -127,
        php_array!["after" => LOGOUT_LISTENER],
    ));
    registry.add_class(ClassMetadata::class(
        "Symfony\\Bundle\\SecurityBundle\\Security\\FirewallContext",
    ));
    registry
}

/// `createContainer($listeners, $logoutListener)`; a class without
/// namespace is one of the test's.
fn create_container(listeners: &[(&str, &str)], logout_listener: Option<&str>) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry()));
    container
        .set_parameter("security.firewalls", php_array!["main"])
        .unwrap();

    for (id, class) in listeners {
        let class = if class.contains('\\') {
            (*class).to_owned()
        } else {
            format!("{NS}{class}")
        };
        container.register(id, Some(&class)).unwrap();
    }
    if let Some(logout_listener) = logout_listener {
        container
            .register(logout_listener, Some(LOGOUT_LISTENER))
            .unwrap();
    }

    let reference = |id: &str| Value::from(Reference::new(id));
    container
        .register(
            "security.firewall.map.context.main",
            Some("Symfony\\Bundle\\SecurityBundle\\Security\\FirewallContext"),
        )
        .unwrap()
        .set_arguments(php_array![
            Value::from(IteratorArgument::new(PhpArray::list(
                listeners.iter().map(|(id, _)| reference(id))
            ))),
            Value::Null,
            logout_listener.map_or(Value::Null, reference),
        ]);
    container
}

/// `getListeners($container)`, their ids.
fn get_listeners(container: &ContainerBuilder) -> Vec<String> {
    values(
        &container
            .get_definition("security.firewall.map.context.main")
            .unwrap()
            .argument(0)
            .unwrap(),
    )
    .values()
    .map(id)
    .collect()
}

fn process(container: &mut ContainerBuilder) {
    SortFirewallListenersPass::new().process(container).unwrap();
}

/// `expectException(InvalidArgumentException::class)` and its message.
fn assert_refused(mut container: ContainerBuilder, message: &str) {
    let error = SortFirewallListenersPass::new()
        .process(&mut container)
        .unwrap_err();
    assert_eq!(
        error.class(),
        "Symfony\\Component\\DependencyInjection\\Exception\\InvalidArgumentException"
    );
    assert!(error.message().contains(message), "{}", error.message());
}

#[test]
fn testConstraintsReorderListenersSharingAPriority() {
    let mut container = create_container(&[("a", "ListenerA"), ("b", "ListenerBeforeA")], None);

    process(&mut container);

    assert_eq!(get_listeners(&container), ["b", "a"]);
}

#[test]
fn testConstraintCrossingAPriorityThrows() {
    let container = create_container(
        &[
            ("p2", "FirewallListenerPriority2"),
            ("p1", "ListenerPriority1BeforePriority2"),
        ],
        None,
    );

    assert_refused(
        container,
        "Cannot order the listeners of firewall \"main\": the priority of \"p1\" (1) contradicts its \"before\" constraint on \"p2\" (2): raise it to 2 or more, remove it, or drop the constraint.",
    );
}

#[test]
fn testConstraintOnAbsentTargetIsIgnored() {
    let mut container = create_container(
        &[("a", "ListenerA"), ("c", "ListenerBetweenLogoutAndAccess")],
        None,
    );

    process(&mut container);

    assert_eq!(get_listeners(&container), ["a", "c"]);
}

#[test]
fn testConstraintsSeeThroughDecorators() {
    let mut container = create_container(
        &[
            ("a", "ListenerA"),
            ("b", "ListenerBeforeA"),
            ("c", "ListenerBeforeServiceA"),
        ],
        None,
    );
    for id in ["a", "b"] {
        container
            .register(&format!("debug.{id}"), Some(&format!("{NS}ListenerC")))
            .unwrap()
            .set_decorated_service(Some(id), None, 0, InvalidBehavior::Exception)
            .unwrap();
    }

    DecoratorServicePass::new().process(&mut container).unwrap();
    ResolveReferencesToAliasesPass::new()
        .process(&mut container)
        .unwrap();
    process(&mut container);

    assert_eq!(get_listeners(&container), ["debug.b", "c", "debug.a"]);
}

#[test]
fn testConstraintsCanTargetAnAlias() {
    let mut container =
        create_container(&[("a", "ListenerA"), ("b", "ListenerBeforeAliasOfA")], None);
    container.set_alias("alias_of_a", "a").unwrap();
    container.set_alias("app.a", "alias_of_a").unwrap();

    process(&mut container);

    assert_eq!(get_listeners(&container), ["b", "a"]);
}

/// The container of the deprecated alias tests.
fn with_deprecated_alias() -> ContainerBuilder {
    let mut container =
        create_container(&[("a", "ListenerA"), ("b", "ListenerBeforeAliasOfA")], None);
    container
        .set_alias("app.a", "a")
        .unwrap()
        .set_deprecated(
            "vendor/pkg",
            "1.0",
            "The \"%alias_id%\" alias is deprecated.",
        )
        .unwrap();
    container
}

/// The deprecations of the pass.
fn deprecations(container: &mut ContainerBuilder) -> Vec<String> {
    symfony_deprecation_contracts::collect(|| process(container))
        .1
        .iter()
        .map(|seen| String::from_utf8_lossy(&seen.message).into_owned())
        .collect()
}

#[test]
fn testConstraintTargetingADeprecatedAliasTriggersItsDeprecation() {
    let mut container = with_deprecated_alias();

    assert_eq!(
        deprecations(&mut container),
        [
            "Since vendor/pkg 1.0: The \"app.a\" alias is deprecated. It is being referenced by the \"before\" constraint of the \"b\" service."
        ]
    );

    assert_eq!(get_listeners(&container), ["b", "a"]);
}

#[test]
fn testConstraintOfADeprecatedListenerTargetingADeprecatedAliasTriggersNoDeprecation() {
    let mut container = with_deprecated_alias();
    container
        .get_definition("b")
        .unwrap()
        .set_deprecated(
            "vendor/pkg",
            "1.0",
            "The \"%service_id%\" service is deprecated.",
        )
        .unwrap();

    assert_eq!(deprecations(&mut container), Vec::<String>::new());

    assert_eq!(get_listeners(&container), ["b", "a"]);
}

#[test]
fn testConstraintsOnTheLogoutListener() {
    let mut container = create_container(
        &[
            ("access", ACCESS_LISTENER),
            ("c", "ListenerBetweenLogoutAndAccess"),
            ("a", "ListenerA"),
        ],
        Some("logout"),
    );

    process(&mut container);

    assert_eq!(get_listeners(&container), ["a", "c", "access"]);
}

#[test]
fn testConstraintAfterTheLogoutListenerAtItsPriorityThrows() {
    assert_refused(
        create_container(
            &[("l", "ListenerAtLogoutPriorityAfterLogout")],
            Some("logout"),
        ),
        "Cannot order the listeners of firewall \"main\": \"l\" cannot run after \"logout\", because the firewall calls the logout listener after every listener of its priority (-127); lower the priority of \"l\" or drop the constraint.",
    );
}

#[test]
fn testConstraintAfterTheLogoutListenerAtAHigherPriorityThrows() {
    assert_refused(
        create_container(&[("a", "ListenerAfterLogout")], Some("logout")),
        "Cannot order the listeners of firewall \"main\": the priority of \"a\" (0) contradicts its \"after\" constraint on \"logout\" (-127): lower it to -127 or less, remove it, or drop the constraint.",
    );
}
