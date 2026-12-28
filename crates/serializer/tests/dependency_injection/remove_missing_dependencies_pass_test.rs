//! RemoveMissingDependenciesPassTest.php at symfony/serializer.
//!
//! Upstream loads `Resources/config/serializer.php`. Here the container
//! gets the definitions of that file that the passes act on, with the same
//! tags.
//!
//! Upstream: symfony/serializer Tests/DependencyInjection/RemoveMissingDependenciesPassTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_serializer::dependency_injection::RemoveMissingDependenciesPass;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, RemoveMissingDependenciesPass as ContainerRemoveMissingDependenciesPass,
};

/// `createContainer()`.
fn create_container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container
        .set_alias("serializer.property_accessor", "property_accessor")
        .unwrap();
    for (id, priority, service) in [
        ("serializer.normalizer.object", -1000, "property_accessor"),
        (
            "serializer.denormalizer.unwrapping",
            1000,
            "property_accessor",
        ),
        ("serializer.normalizer.translatable", -920, "translator"),
    ] {
        container
            .register(id, None)
            .unwrap()
            .add_tag(
                "serializer.normalizer",
                php_array!["built_in" => true, "priority" => priority],
            )
            .add_tag(
                "container.remove_if_missing",
                php_array!["service" => service],
            );
    }
    container
        .register("serializer.normalizer.property", None)
        .unwrap()
        .add_tag("kernel.reset", PhpArray::new());
    container
}

fn process(container: &mut ContainerBuilder) {
    ContainerRemoveMissingDependenciesPass
        .process(container)
        .unwrap();
    RemoveMissingDependenciesPass::new()
        .process(container)
        .unwrap();
    assert!(container.has("serializer.normalizer.property"));
}

const PROPERTY_ACCESS_DEPENDENTS: [&str; 3] = [
    "serializer.property_accessor",
    "serializer.normalizer.object",
    "serializer.denormalizer.unwrapping",
];

#[test]
fn testThePropertyAccessDependentsAreKeptWhenAPropertyAccessorIsRegistered() {
    let mut container = create_container();
    container.register("property_accessor", None).unwrap();

    process(&mut container);

    for id in PROPERTY_ACCESS_DEPENDENTS {
        assert!(container.has(id), "{id}");
    }
}

#[test]
fn testThePropertyAccessDependentsAreDroppedWithoutAPropertyAccessor() {
    let mut container = create_container();

    process(&mut container);

    for id in PROPERTY_ACCESS_DEPENDENTS {
        assert!(!container.has(id), "{id}");
    }
}

#[test]
fn testTheTranslatableNormalizerGoesWithTheTranslator() {
    let mut container = create_container();

    process(&mut container);

    assert!(!container.has("serializer.normalizer.translatable"));
}
