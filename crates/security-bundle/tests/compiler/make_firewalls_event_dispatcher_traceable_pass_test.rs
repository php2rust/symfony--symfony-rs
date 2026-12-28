//! Port of Symfony\Bundle\SecurityBundle\Tests\DependencyInjection\Compiler\MakeFirewallsEventDispatcherTraceablePassTest.php.
//!
//! The extension is the bundle's (`getContainerExtension()`), which has
//! the factories `SecurityBundle::build()` adds in PHP. The classes are
//! those PHP declares (`passes_recorded`).
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/Compiler/MakeFirewallsEventDispatcherTraceablePassTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_security_bundle::SecurityBundle;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::compiler::{DecoratorServicePass, Pass, PassType};
use symfony_dependency_injection::kernel::bundle_interface::BundleInterface;

/// `setUp()`.
fn container() -> ContainerBuilder {
    let mut container = crate::passes_recorded::container();
    container
        .register("request_stack", Some("stdClass"))
        .unwrap();
    container
        .register(
            "event_dispatcher",
            Some("Symfony\\Component\\EventDispatcher\\EventDispatcher"),
        )
        .unwrap();
    container
        .register(
            "debug.stopwatch",
            Some("Symfony\\Component\\Stopwatch\\Stopwatch"),
        )
        .unwrap();

    let security_bundle = SecurityBundle::new();
    let extension = security_bundle.get_container_extension().unwrap().unwrap();
    container.register_extension(extension);
    container
        .load_from_extension(
            "security",
            Some(php_array! {
                "firewalls" => php_array! {
                    "main" => php_array! { "pattern" => "/", "http_basic" => true },
                },
            }),
        )
        .unwrap();

    container
        .add_compiler_pass(
            Pass::new(DecoratorServicePass::new()),
            PassType::Optimize,
            0,
        )
        .unwrap();
    container
        .get_compiler_pass_config()
        .set_removing_passes(Vec::new());
    container
        .get_compiler_pass_config()
        .set_after_removing_passes(Vec::new());

    security_bundle.build(&mut container).unwrap();
    container
}

#[test]
fn testEventDispatcherIsDecoratedOnDebugMode() {
    let mut container = container();
    container.set_parameter("kernel.debug", true).unwrap();

    container.compile(false).unwrap();

    let dispatcher_definition = container
        .find_definition("security.event_dispatcher.main")
        .unwrap();

    assert_eq!(
        Some("Symfony\\Component\\EventDispatcher\\Debug\\TraceableEventDispatcher".to_owned()),
        dispatcher_definition.class()
    );
    assert!(
        Value::Array(dispatcher_definition.tag("event_dispatcher.dispatcher")).identical(
            &Value::Array(php_array![
                php_array! { "name" => "security.event_dispatcher.main" }
            ])
        )
    );
}

#[test]
fn testEventDispatcherIsNotDecoratedOnNonDebugMode() {
    let mut container = container();
    container.set_parameter("kernel.debug", false).unwrap();

    container.compile(false).unwrap();

    let dispatcher_definition = container
        .find_definition("security.event_dispatcher.main")
        .unwrap();

    assert_eq!(
        Some("Symfony\\Component\\EventDispatcher\\EventDispatcher".to_owned()),
        dispatcher_definition.class()
    );
}
