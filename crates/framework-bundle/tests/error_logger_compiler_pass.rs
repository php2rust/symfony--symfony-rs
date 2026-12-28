//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\Compiler\ErrorLoggerCompilerPassTest.php.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/Compiler/ErrorLoggerCompilerPassTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_framework_bundle::dependency_injection::compiler::ErrorLoggerCompilerPass;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, InvalidBehavior, Reference};

const ERROR_HANDLER_CONFIGURATOR: &str =
    "Symfony\\Bundle\\FrameworkBundle\\ErrorHandler\\ErrorHandlerConfigurator";

fn reference(value: &Value) -> Reference {
    Reference::from_value(value).expect("a reference").clone()
}

fn create_container(logger: Option<Reference>) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.register("monolog.logger.php", None).unwrap();
    container
        .register("monolog.logger.deprecation", None)
        .unwrap();
    container
        .register(
            "debug.error_handler_configurator",
            Some(ERROR_HANDLER_CONFIGURATOR),
        )
        .unwrap()
        .set_arguments(PhpArray::list([
            logger.map_or(Value::Null, Value::from),
            Value::Null,
            Value::Null,
            Value::Bool(true),
            Value::Bool(true),
            Value::Null,
        ]));
    container
}

#[test]
fn testMonologLoggersAreUsed() {
    let mut container = create_container(Some(Reference::with_behavior(
        "logger",
        InvalidBehavior::Null,
    )));

    ErrorLoggerCompilerPass::new()
        .process(&mut container)
        .unwrap();

    let definition = container
        .get_definition("debug.error_handler_configurator")
        .unwrap();
    let php = reference(&definition.argument(0).unwrap());
    assert_eq!(
        ("monolog.logger.php", InvalidBehavior::Exception),
        (php.id(), php.invalid_behavior())
    );
    let deprecation = reference(&definition.argument(5).unwrap());
    assert_eq!(
        ("monolog.logger.deprecation", InvalidBehavior::Exception),
        (deprecation.id(), deprecation.invalid_behavior())
    );
}

#[test]
fn testPhpLoggerIsNotUsedWhenLoggingIsDisabled() {
    let mut container = create_container(None);

    ErrorLoggerCompilerPass::new()
        .process(&mut container)
        .unwrap();

    let definition = container
        .get_definition("debug.error_handler_configurator")
        .unwrap();
    assert!(definition.argument(0).unwrap().is_null());
    let deprecation = reference(&definition.argument(5).unwrap());
    assert_eq!(
        ("monolog.logger.deprecation", InvalidBehavior::Exception),
        (deprecation.id(), deprecation.invalid_behavior())
    );
}
