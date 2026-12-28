//! Port of Symfony\Component\HttpKernel\Tests\DependencyInjection\ControllerAttributesListenerPassTest.php.
//!
//! Upstream: symfony/http-kernel Tests/DependencyInjection/ControllerAttributesListenerPassTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_http_kernel::dependency_injection::ControllerAttributesListenerPass;
use php2rs_rustfony_http_kernel::http_kernel::KernelEvents;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

const NS: &str = "Symfony\\Component\\HttpKernel\\Tests\\DependencyInjection\\";
const CONTROLLER_ATTRIBUTES_LISTENER: &str =
    "Symfony\\Component\\HttpKernel\\EventListener\\ControllerAttributesListener";

fn add_listener(dispatcher: &Definition, event: &str, service: &str, method: &str) {
    dispatcher
        .add_method_call(
            "addListener",
            php_array![
                event,
                php_array![Value::from(Reference::new(service)), method],
                0
            ],
            false,
        )
        .unwrap();
}

/// `new Definition(ControllerAttributesListener::class, [[]])`, set as
/// `kernel.controller_attributes_listener`.
fn listener(container: &mut ContainerBuilder) -> Definition {
    let listener = Definition::new(
        Some(CONTROLLER_ATTRIBUTES_LISTENER),
        PhpArray::list([Value::Array(PhpArray::new())]),
    );
    container
        .set_definition("kernel.controller_attributes_listener", listener)
        .unwrap()
}

#[test]
fn testCollectsAttributeListenersByKernelEvent() {
    let mut container = ContainerBuilder::new();
    let test_attribute = format!("{NS}TestAttribute");
    let another_attribute = format!("{NS}AnotherAttribute");

    let dispatcher = Definition::new(None, PhpArray::new());
    add_listener(
        &dispatcher,
        &format!("{}.{test_attribute}", KernelEvents::CONTROLLER),
        "listener.service",
        "onKernelController",
    );
    add_listener(
        &dispatcher,
        &format!("{}.{another_attribute}", KernelEvents::RESPONSE),
        "listener.service",
        "onKernelResponse",
    );
    add_listener(
        &dispatcher,
        KernelEvents::REQUEST,
        "other.service",
        "onKernelRequest",
    );
    container
        .set_definition("event_dispatcher", dispatcher)
        .unwrap();

    let listener = listener(&mut container);

    ControllerAttributesListenerPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(
        Value::Array(php_array![
            KernelEvents::CONTROLLER => php_array![test_attribute.as_str() => true],
            KernelEvents::RESPONSE => php_array![another_attribute.as_str() => true],
        ]),
        listener.argument(0).unwrap()
    );
}

#[test]
fn testSetsEmptyConfigurationWhenNoAttributeListenersAreRegistered() {
    let mut container = ContainerBuilder::new();

    let dispatcher = Definition::new(None, PhpArray::new());
    add_listener(
        &dispatcher,
        KernelEvents::REQUEST,
        "listener.service",
        "onKernelRequest",
    );
    container
        .set_definition("event_dispatcher", dispatcher)
        .unwrap();

    let listener = listener(&mut container);

    ControllerAttributesListenerPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(Value::Array(PhpArray::new()), listener.argument(0).unwrap());
}
