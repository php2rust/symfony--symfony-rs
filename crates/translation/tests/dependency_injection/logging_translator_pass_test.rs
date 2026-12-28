//! Port of Symfony\Component\Translation\Tests\DependencyInjection\LoggingTranslatorPassTest.php.
//!
//! The class metadata stands for what PHP reflects of `Translator`.
//!
//! Upstream: symfony/translation Tests/DependencyInjection/LoggingTranslatorPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_translation::dependency_injection::{
    LoggingTranslatorPass, TRANSLATOR_BAG_INTERFACE, TRANSLATOR_INTERFACE,
};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference};

const TRANSLATOR: &str = "Symfony\\Component\\Translation\\Translator";

/// The definitions and aliases of `container`.
fn counts(container: &ContainerBuilder) -> (usize, usize) {
    (
        container.get_definitions().len(),
        container.get_aliases().len(),
    )
}

#[test]
fn testProcess() {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::interface(TRANSLATOR_INTERFACE));
    registry.add_class(ClassMetadata::interface(TRANSLATOR_BAG_INTERFACE));
    registry.add_class(
        ClassMetadata::class(TRANSLATOR)
            .with_interfaces(&[TRANSLATOR_INTERFACE, TRANSLATOR_BAG_INTERFACE]),
    );
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container.set_parameter("translator.logging", true).unwrap();
    container
        .set_parameter("translator.class", TRANSLATOR)
        .unwrap();
    container.register("monolog.logger", None).unwrap();
    container.set_alias("logger", "monolog.logger").unwrap();
    container
        .register("translator.default", Some("%translator.class%"))
        .unwrap();
    container
        .register("translator.logging", Some("%translator.class%"))
        .unwrap();
    container
        .set_alias("translator", "translator.default")
        .unwrap();
    let translation_warmer_definition = container.register("translation.warmer", None).unwrap();
    translation_warmer_definition
        .add_argument(Reference::new("translator"))
        .add_tag(
            "container.service_subscriber",
            php_array!["id" => "translator"],
        )
        .add_tag("container.service_subscriber", php_array!["id" => "foo"]);

    LoggingTranslatorPass.process(&mut container).unwrap();

    assert!(loose_equals(
        &Value::Array(php_array![
            "container.service_subscriber" => php_array![
                php_array!["id" => "foo"],
                php_array!["key" => "translator", "id" => "translator.logging.inner"],
            ],
        ]),
        &Value::Array(translation_warmer_definition.tags())
    ));
}

#[test]
fn testThatCompilerPassIsIgnoredIfThereIsNotLoggerDefinition() {
    let mut container = ContainerBuilder::new();
    container.register("identity_translator", None).unwrap();
    container
        .set_alias("translator", "identity_translator")
        .unwrap();

    let before = counts(&container);

    LoggingTranslatorPass.process(&mut container).unwrap();

    // the container is untouched (i.e. no new definitions or aliases)
    assert_eq!(before, counts(&container));
}

#[test]
fn testThatCompilerPassIsIgnoredIfThereIsNotTranslatorDefinition() {
    let mut container = ContainerBuilder::new();
    container.register("monolog.logger", None).unwrap();
    container.set_alias("logger", "monolog.logger").unwrap();

    let before = counts(&container);

    LoggingTranslatorPass.process(&mut container).unwrap();

    // the container is untouched (i.e. no new definitions or aliases)
    assert_eq!(before, counts(&container));
}
