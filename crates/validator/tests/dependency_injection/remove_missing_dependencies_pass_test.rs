//! Port of `Tests/DependencyInjection/RemoveMissingDependenciesPassTest.php`.
//!
//! The container loads `Resources/config/validator.php` with the bundle's
//! extension, which also sets the hidden parameter of the domain.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Tests/DependencyInjection/RemoveMissingDependenciesPassTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_validator::bundle::ValidationBundle;
use php2rs_rustfony_validator::dependency_injection::{
    RemoveMissingDependenciesPass, register_classes,
};
use symfony_bundle_test::{container, load, registry};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::compiler::{
    CompilerPassInterface as _,
    RemoveMissingDependenciesPass as ContainerRemoveMissingDependenciesPass,
};

const LOADER: &str = "validator.property_info_loader";

fn create_container() -> ContainerBuilder {
    let container = container(
        &registry(register_classes),
        &php_array![
            "kernel.debug" => false,
            "kernel.project_dir" => "/app",
            "kernel.build_dir" => "/app/var",
            "kernel.cache_dir" => "/app/var",
            "kernel.bundles_metadata" => PhpArray::new(),
        ],
    )
    .expect("a container");
    load(&ValidationBundle::bundle(), &[], container).expect("a container")
}

fn process(container: &mut ContainerBuilder) {
    ContainerRemoveMissingDependenciesPass
        .process(container)
        .expect("process");
    RemoveMissingDependenciesPass::new()
        .process(container)
        .expect("process");
}

#[test]
fn testThePropertyInfoLoaderIsKeptWhenTheExtractorIsAvailable() {
    let mut container = create_container();
    container
        .register("property_info", Some("stdClass"))
        .expect("a definition");

    process(&mut container);

    assert!(container.has_definition(LOADER));
}

#[test]
fn testThePropertyInfoLoaderIsRemovedWhenTheExtractorIsMissing() {
    let mut container = create_container();

    process(&mut container);

    assert!(!container.has_definition(LOADER));
}

#[test]
fn testTheConfiguredTranslationDomainWinsOverTheDefault() {
    let mut container = create_container();
    for (name, value) in [
        ("validator.translation_domain", "validators"),
        (".validator.translation_domain", "messages"),
    ] {
        container.set_parameter(name, value).expect("setParameter");
    }

    process(&mut container);

    assert_eq!(
        Value::from("messages"),
        container
            .get_parameter("validator.translation_domain")
            .expect("a parameter")
    );
    assert!(!container.has_parameter(".validator.translation_domain"));
}
