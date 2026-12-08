//! Port of Symfony\Component\HttpKernel\Tests\DependencyInjection\LoggerPassTest.php.
//!
//! Not ported (pending): testResetIgnoresDecoratorWithoutClearMethod,
//! which creates the `ServicesResetter` and a `NullLogger` decorator.
//!
//! Upstream: symfony/http-kernel Tests/DependencyInjection/LoggerPassTest.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_http_kernel::dependency_injection::LoggerPass;

const LOGGER_INTERFACE: &str = "Psr\\Log\\LoggerInterface";

fn process(container: &mut ContainerBuilder) {
    LoggerPass::new().process(container).unwrap();
}

#[test]
fn testAlwaysSetAutowiringAlias() {
    let mut container = ContainerBuilder::new();
    container.register("logger", Some("Foo")).unwrap();

    process(&mut container);

    assert!(!container.get_alias(LOGGER_INTERFACE).unwrap().is_public());
}

#[test]
fn testDoNotOverrideExistingLogger() {
    let mut container = ContainerBuilder::new();
    container.register("logger", Some("Foo")).unwrap();

    process(&mut container);

    assert_eq!(
        Some("Foo".to_string()),
        container.get_definition("logger").unwrap().class()
    );
}

#[test]
fn testRegisterLogger() {
    let mut container = ContainerBuilder::new();
    container.set_parameter("kernel.debug", false).unwrap();

    process(&mut container);

    let definition = container.get_definition("logger").unwrap();
    assert_eq!(
        Some("Symfony\\Component\\HttpKernel\\Log\\Logger".to_string()),
        definition.class()
    );
    assert!(!definition.is_public());
}

#[test]
fn testRegisteredLoggerIsResetBetweenRequests() {
    let mut container = ContainerBuilder::new();
    container.set_parameter("kernel.debug", true).unwrap();

    process(&mut container);

    let expected: PhpArray = php_array![php_array!["method" => "clear", "on_invalid" => "ignore"]];
    assert_eq!(
        expected,
        container
            .get_definition("logger")
            .unwrap()
            .tag("kernel.reset")
    );
}

#[test]
fn testAutowiringAliasIsPreserved() {
    let mut container = ContainerBuilder::new();
    container.set_parameter("kernel.debug", false).unwrap();
    container.set_alias(LOGGER_INTERFACE, "my_logger").unwrap();

    process(&mut container);

    assert_eq!(
        "my_logger",
        container.get_alias(LOGGER_INTERFACE).unwrap().to_string()
    );
}
