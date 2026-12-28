//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\Compiler\ReportMissingDependenciesPassTest.php.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/Compiler/ReportMissingDependenciesPassTest.php

use std::sync::{Arc, PoisonError};

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_framework_bundle::FrameworkBundle;
use php2rs_rustfony_framework_bundle::dependency_injection::compiler::ReportMissingDependenciesPass;
use php2rs_rustfony_framework_bundle::dependency_injection::configuration::Platform;
use php2rs_rustfony_framework_bundle::framework_bundle::FORM_PASS;
use php2rs_rustfony_framework_bundle::resources::config::{CONFIG_DIR, php_files};
use rstest::rstest;
use symfony_config::FileLocator;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, Pass, RemoveMissingDependenciesPass,
};
use symfony_dependency_injection::kernel::BundleInterface;
use symfony_dependency_injection::loader::{PhpFileLoader, shared};
use symfony_dependency_injection::{ContainerBuilder, Reference};
use symfony_form::dependency_injection::FormPass;
use symfony_serializer::bundle::SerializerBundle;

use super::{none, reference, register};

const RESOLVER: &str = "argument_resolver.request_payload";

/// Loads a configuration file, then registers `needed` and drops what
/// lacks a dependency.
fn load_config(file: &str, needed: &[(&str, &str)]) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_parameter("kernel.debug", false).unwrap();
    let container = shared(container);
    let dir = format!("vendor://{CONFIG_DIR}");
    let loader = PhpFileLoader::new(
        container.clone(),
        Arc::new(FileLocator::new([dir.as_bytes()])),
        None,
        false,
    );
    for (path, php) in php_files() {
        loader.register(&path, php);
    }
    loader.load(&Value::from(file), None).unwrap();
    drop(loader);

    let mut container = container.lock().unwrap_or_else(PoisonError::into_inner);
    for (_, needed) in needed {
        register(&mut container, needed, None);
    }
    RemoveMissingDependenciesPass
        .process(&mut container)
        .unwrap();
    std::mem::take(&mut *container)
}

/// `dependents`: service id => the service it needs.
#[rstest]
#[case::console("console.php", &[
    ("console.command.router_debug", "router"),
    ("console.command.serializer_debug", "serializer"),
    ("console.command.validator_debug", "validator"),
    (".console.validate_question_input_listener", "validator"),
])]
#[case::form("form.php", &[
    ("form.type_extension.form.html_sanitizer", "html_sanitizer"),
])]
fn testTheContainerDropsWhatThisBundleCannotWire(
    #[case] file: &str,
    #[case] dependents: &[(&str, &str)],
) {
    let kept = load_config(file, dependents);
    let dropped = load_config(file, &[]);

    for (id, needed) in dependents {
        assert!(kept.has(id), "{id}");
        assert!(
            !dropped.has(id),
            "\"{id}\" is dropped without \"{needed}\"."
        );
    }
}

fn create_container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    register(&mut container, "webhook.transport", None);
    register(&mut container, RESOLVER, None)
        .add_argument(reference("serializer"))
        .add_tag("kernel.event_subscriber", none());
    container
}

fn process(container: &mut ContainerBuilder) {
    ReportMissingDependenciesPass::new()
        .process(container)
        .unwrap();
}

#[test]
fn testTheServicesThatCannotBeDroppedReportWhatIsMissing() {
    let mut container = create_container();

    process(&mut container);

    let transport = container.get_definition("webhook.transport").unwrap();
    assert!(transport.has_tag("container.error"));
    assert!(transport.errors()[0].contains("You cannot use the \"webhook transport\" service"));

    let resolver = container.get_definition(RESOLVER).unwrap();
    assert!(resolver.has_tag("container.error"));
    assert!(!resolver.has_tag("kernel.event_subscriber"));
    assert!(
        resolver.errors()[0]
            .contains("You can neither use \"#[MapRequestPayload]\" nor \"#[MapQueryString]\"")
    );
}

#[test]
fn testAResolverPointedAtAnotherSerializerIsLeftToTheContainer() {
    let mut container = create_container();
    let resolver = container.get_definition(RESOLVER).unwrap();
    resolver
        .replace_argument(0, Reference::new("app.serializer"))
        .unwrap();

    process(&mut container);

    assert!(!resolver.has_tag("container.error"));
    assert!(resolver.has_tag("kernel.event_subscriber"));
    let serializer = resolver.argument(0).unwrap();
    assert_eq!(1, resolver.arguments().len());
    assert_eq!(
        "app.serializer",
        Reference::from_value(&serializer).unwrap().id()
    );
}

#[test]
fn testAResolverRedefinedWithNamedArgumentsIsLeftAloneWhenTheSerializerExists() {
    let mut container = create_container();
    register(&mut container, "serializer", None);
    let resolver = container.get_definition(RESOLVER).unwrap();
    resolver.set_arguments(php_array!["$serializer" => reference("serializer.api")]);

    process(&mut container);

    assert!(!resolver.has_tag("container.error"));
    assert_eq!(1, resolver.arguments().len());
    let arguments = resolver.arguments();
    let serializer = arguments.get(&"$serializer".into()).unwrap();
    assert_eq!(
        "serializer.api",
        Reference::from_value(serializer).unwrap().id()
    );
}

#[test]
fn testAResolverRedefinedWithNamedArgumentsIsReportedWithoutTheSerializer() {
    let mut container = create_container();
    let resolver = container.get_definition(RESOLVER).unwrap();
    resolver.set_arguments(php_array!["$serializer" => reference("serializer")]);

    process(&mut container);

    assert!(resolver.has_tag("container.error"));
    assert!(!resolver.has_tag("kernel.event_subscriber"));
}

#[test]
fn testTheContainerDropsTheUnwirableServicesBeforeAnythingCollectsThem() {
    // the bundles register their passes at the default priority, and SerializerBundle builds
    // before this one, so only a pass the container itself registers can beat both collectors
    let mut registry = ClassRegistry::new();
    registry.add_class(
        ClassMetadata::class(FORM_PASS)
            .with_constructor(|_| Ok(Pass::new(FormPass::new()).to_value())),
    );
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container.set_parameter("kernel.debug", false).unwrap();
    SerializerBundle::bundle().build(&mut container).unwrap();
    FrameworkBundle::new(Platform::default())
        .build(&mut container)
        .unwrap();

    let passes = container
        .get_compiler_pass_config()
        .get_before_optimization_passes();
    let order = |class: &str| {
        passes
            .iter()
            .position(|pass| pass.class() == class)
            .unwrap_or_else(|| panic!("{class} is not registered"))
    };
    let remove = order(RemoveMissingDependenciesPass.class());
    for collector in [
        FORM_PASS,
        "Symfony\\Component\\Serializer\\DependencyInjection\\SerializerPass",
    ] {
        assert!(remove < order(collector), "{collector}");
    }
}
