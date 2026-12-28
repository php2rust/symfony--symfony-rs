//! Port of Symfony\Component\Translation\Tests\DependencyInjection\DataCollectorTranslatorPassTest.php.
//!
//! The class metadata stands for what PHP reflects: `Translator`
//! implements `TranslatorBagInterface`, the test's
//! `TranslatorWithoutTranslatorBag` only `TranslatorInterface`.
//!
//! Upstream: symfony/translation Tests/DependencyInjection/DataCollectorTranslatorPassTest.php

use std::sync::Arc;

use php2rs_rustfony_translation::dependency_injection::{
    DataCollectorTranslatorPass, TRANSLATOR_BAG_INTERFACE, TRANSLATOR_INTERFACE,
};
use rstest::{fixture, rstest};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, InvalidBehavior, Reference};

const TRANSLATOR: &str = "Symfony\\Component\\Translation\\Translator";
const TRANSLATOR_WITHOUT_TRANSLATOR_BAG: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\DependencyInjection\\Compiler\\TranslatorWithoutTranslatorBag";

/// `setUp()`.
#[fixture]
fn container() -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::interface(TRANSLATOR_INTERFACE));
    registry.add_class(ClassMetadata::interface(TRANSLATOR_BAG_INTERFACE));
    registry.add_class(
        ClassMetadata::class(TRANSLATOR)
            .with_interfaces(&[TRANSLATOR_INTERFACE, TRANSLATOR_BAG_INTERFACE]),
    );
    registry.add_class(
        ClassMetadata::class(TRANSLATOR_WITHOUT_TRANSLATOR_BAG)
            .with_interfaces(&[TRANSLATOR_INTERFACE]),
    );
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));

    container
        .set_parameter("translator_implementing_bag", TRANSLATOR)
        .unwrap();
    container
        .set_parameter(
            "translator_not_implementing_bag",
            TRANSLATOR_WITHOUT_TRANSLATOR_BAG,
        )
        .unwrap();

    container
        .register(
            "translator.data_collector",
            Some("Symfony\\Component\\Translation\\DataCollectorTranslator"),
        )
        .unwrap()
        .set_decorated_service(Some("translator"), None, 0, InvalidBehavior::Exception)
        .unwrap()
        .add_argument(Reference::new("translator.data_collector.inner"));

    container
        .register(
            "data_collector.translation",
            Some("Symfony\\Component\\Translation\\DataCollector\\TranslationDataCollector"),
        )
        .unwrap()
        .add_argument(Reference::new("translator.data_collector"));

    container
}

/// `register('translator', $class)`, then the pass.
fn process(mut container: ContainerBuilder, class: &str) -> ContainerBuilder {
    container.register("translator", Some(class)).unwrap();

    DataCollectorTranslatorPass.process(&mut container).unwrap();

    container
}

#[rstest]
#[case::translator(TRANSLATOR)]
#[case::parameter("%translator_implementing_bag%")]
fn testProcessKeepsDataCollectorTranslatorIfItImplementsTranslatorBagInterface(
    container: ContainerBuilder,
    #[case] class: &str,
) {
    let container = process(container, class);

    assert!(container.has_definition("translator.data_collector"));
}

#[rstest]
#[case::translator(TRANSLATOR)]
#[case::parameter("%translator_implementing_bag%")]
fn testProcessKeepsDataCollectorIfTranslatorImplementsTranslatorBagInterface(
    container: ContainerBuilder,
    #[case] class: &str,
) {
    let container = process(container, class);

    assert!(container.has_definition("data_collector.translation"));
}

#[rstest]
#[case::translator(TRANSLATOR_WITHOUT_TRANSLATOR_BAG)]
#[case::parameter("%translator_not_implementing_bag%")]
fn testProcessRemovesDataCollectorTranslatorIfItDoesNotImplementTranslatorBagInterface(
    container: ContainerBuilder,
    #[case] class: &str,
) {
    let container = process(container, class);

    assert!(!container.has_definition("translator.data_collector"));
}

#[rstest]
#[case::translator(TRANSLATOR_WITHOUT_TRANSLATOR_BAG)]
#[case::parameter("%translator_not_implementing_bag%")]
fn testProcessRemovesDataCollectorIfTranslatorDoesNotImplementTranslatorBagInterface(
    container: ContainerBuilder,
    #[case] class: &str,
) {
    let container = process(container, class);

    assert!(!container.has_definition("data_collector.translation"));
}
