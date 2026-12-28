//! Port of Symfony\Component\HttpKernel\Tests\DependencyInjection\LoggerPassTest.php.
//!
//! testResetIgnoresDecoratorWithoutClearMethod creates the services from
//! a class registry with the constructors of `ServicesResetter`,
//! `NullLogger` and http-kernel's `Logger`, in a shared builder.
//!
//! Upstream: symfony/http-kernel Tests/DependencyInjection/LoggerPassTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_http_kernel::dependency_injection::LoggerPass;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, Pass, PassType, ResettableServicePass,
};
use symfony_dependency_injection::container_interface::{ContainerInterface, InvalidBehavior};
use symfony_dependency_injection::services_resetter::{SERVICES_RESETTER_CLASS, ServicesResetter};
use symfony_dependency_injection::{ContainerBuilder, logger_object, services_resetter};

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

#[test]
fn testResetIgnoresDecoratorWithoutClearMethod() {
    let mut registry = ClassRegistry::new();
    services_resetter::register_classes(&mut registry);
    logger_object::register_classes(&mut registry);
    php2rs_rustfony_http_kernel::log::register_classes(&mut registry);

    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container.set_parameter("kernel.debug", true).unwrap();
    container
        .register("services_resetter", Some(SERVICES_RESETTER_CLASS))
        .unwrap()
        .set_public(true)
        .set_arguments(PhpArray::list([Value::Null, Value::Array(PhpArray::new())]));
    container
        .register("decorating_logger", Some("Psr\\Log\\NullLogger"))
        .unwrap()
        .set_public(true)
        .set_decorated_service(Some("logger"), None, 0, InvalidBehavior::Exception)
        .unwrap();
    container
        .add_compiler_pass(
            Pass::new(LoggerPass::new()),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container
        .add_compiler_pass(
            Pass::new(ResettableServicePass),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container.compile(false).unwrap();

    let container = Arc::new(Mutex::new(container));
    container
        .lock()
        .unwrap()
        .set_shared(Arc::downgrade(&container));

    container
        .get("decorating_logger", InvalidBehavior::Exception)
        .unwrap();

    let resetter = container
        .get("services_resetter", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let resetter = resetter
        .as_object()
        .and_then(|o| o.downcast_ref::<ServicesResetter>())
        .expect("a ServicesResetter");

    // `$this->expectNotToPerformAssertions()`: reset() does not throw.
    resetter.reset().unwrap();
}
