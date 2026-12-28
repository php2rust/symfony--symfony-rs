//! Port of `Tests/DependencyInjection/Compiler/RemoveUnusedChannelListenerPassTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/Compiler/RemoveUnusedChannelListenerPassTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::dependency_injection::compiler::RemoveUnusedChannelListenerPass;
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface as _;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

use crate::definitions::{id, values};

/// `createContainer()`.
fn create_container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter("security.firewalls", php_array!["main", "api"])
        .unwrap();
    for (id, class) in [
        (
            "security.access_map",
            "Symfony\\Component\\Security\\Http\\AccessMap",
        ),
        (
            "security.channel_listener",
            "Symfony\\Component\\Security\\Http\\Firewall\\ChannelListener",
        ),
        (
            "security.access_listener",
            "Symfony\\Component\\Security\\Http\\Firewall\\AccessListener",
        ),
    ] {
        container.register(id, Some(class)).unwrap();
    }

    for firewall in ["main", "api"] {
        container
            .register(
                &format!("security.firewall.map.context.{firewall}"),
                Some("Symfony\\Bundle\\SecurityBundle\\Security\\FirewallContext"),
            )
            .unwrap()
            .set_argument(
                0,
                Value::from(IteratorArgument::new(php_array![
                    Value::from(Reference::new("security.channel_listener")),
                    Value::from(Reference::new("security.access_listener")),
                ])),
            );
    }
    container
}

/// `->addMethodCall('add', [new Definition(PathRequestMatcher::class, [$path]), ...$arguments])`.
fn add_rule(container: &ContainerBuilder, path: &str, roles: PhpArray, channel: Option<Value>) {
    let matcher = Definition::new(
        Some("Symfony\\Component\\HttpFoundation\\RequestMatcher\\PathRequestMatcher"),
        php_array![path],
    );
    let mut arguments = php_array![Value::from(matcher), roles];
    if let Some(channel) = channel {
        arguments.push(channel).unwrap();
    }
    container
        .get_definition("security.access_map")
        .unwrap()
        .add_method_call("add", arguments, false)
        .unwrap();
}

/// The ids of the listeners of a firewall, after the pass.
fn listeners(container: &ContainerBuilder, firewall: &str) -> Vec<String> {
    values(
        &container
            .get_definition(&format!("security.firewall.map.context.{firewall}"))
            .unwrap()
            .argument(0)
            .unwrap(),
    )
    .values()
    .map(id)
    .collect()
}

fn process(container: &mut ContainerBuilder) {
    RemoveUnusedChannelListenerPass::new()
        .process(container)
        .unwrap();
}

#[test]
fn testChannelListenerIsRemovedWhenNoRuleRequiresAChannel() {
    let mut container = create_container();
    add_rule(
        &container,
        "^/admin",
        php_array!["ROLE_ADMIN"],
        Some(Value::Null),
    );
    add_rule(&container, "^/me", php_array!["ROLE_USER"], None);

    process(&mut container);

    assert_eq!(listeners(&container, "main"), ["security.access_listener"]);
    assert_eq!(listeners(&container, "api"), ["security.access_listener"]);
}

#[test]
fn testChannelListenerIsKeptWhenARuleRequiresAChannel() {
    let mut container = create_container();
    add_rule(
        &container,
        "^/admin",
        php_array!["ROLE_ADMIN"],
        Some(Value::Null),
    );
    add_rule(
        &container,
        "^/login",
        PhpArray::new(),
        Some(Value::from("https")),
    );

    process(&mut container);

    assert_eq!(
        listeners(&container, "main"),
        ["security.channel_listener", "security.access_listener"]
    );
}

#[test]
fn testChannelListenerIsKeptWhenTheAccessMapIsReplaced() {
    let mut container = create_container();
    container
        .get_definition("security.access_map")
        .unwrap()
        .set_class(Some(
            "Symfony\\Bundle\\SecurityBundle\\Tests\\DependencyInjection\\Compiler\\CustomAccessMap",
        ));

    process(&mut container);

    assert_eq!(
        listeners(&container, "main"),
        ["security.channel_listener", "security.access_listener"]
    );
}

#[test]
fn testChannelListenerIsKeptWhenTheAccessMapIsConfigured() {
    let mut container = create_container();
    container
        .get_definition("security.access_map")
        .unwrap()
        .set_configurator(php_array![
            Value::from(Reference::new("app.access_map_configurator")),
            "configure",
        ]);

    process(&mut container);

    assert_eq!(
        listeners(&container, "main"),
        ["security.channel_listener", "security.access_listener"]
    );
}
