//! Port of Tests/DependencyInjection/RemoveMissingDependenciesPassTest.php.
//!
//! The container loads the configuration files with the bundle's
//! extension.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Tests/DependencyInjection/RemoveMissingDependenciesPassTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_mailer::bundle::MailerBundle;
use php2rs_rustfony_mailer::dependency_injection::{
    RemoveMissingDependenciesPass, register_classes,
};
use symfony_bundle_test::{assert_equals, container, load, registry};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface as _,
    RemoveMissingDependenciesPass as ContainerRemoveMissingDependenciesPass,
};
use symfony_dependency_injection::{ContainerBuilder, InvalidBehavior, Reference};

fn create_container() -> ContainerBuilder {
    let temp_dir = std::env::temp_dir().to_string_lossy().into_owned();
    let container = container(
        &registry(register_classes),
        &php_array![
            "kernel.debug" => false,
            "kernel.project_dir" => "/app",
            "kernel.build_dir" => temp_dir.as_str(),
            "kernel.cache_dir" => temp_dir.as_str(),
        ],
    )
    .unwrap();
    load(&MailerBundle::bundle(), &[], container).unwrap()
}

fn process(container: &mut ContainerBuilder) {
    ContainerRemoveMissingDependenciesPass
        .process(container)
        .unwrap();
    RemoveMissingDependenciesPass::new()
        .process(container)
        .unwrap();
}

/// `$container->getDefinition('mailer.message_logger_listener')->getArguments()`.
fn listener_arguments(container: &ContainerBuilder) -> PhpArray {
    container
        .get_definition("mailer.message_logger_listener")
        .unwrap()
        .arguments()
}

#[test]
fn testTheDataCollectorIsKeptWhenTheProfilerExists() {
    let mut container = create_container();
    container.register("profiler", None).unwrap();

    process(&mut container);

    assert!(container.has_definition("mailer.data_collector"));
}

#[test]
fn testTheDataCollectorIsDroppedWhenTheProfilerIsMissing() {
    let mut container = create_container();

    process(&mut container);

    assert!(!container.has_definition("mailer.data_collector"));
}

#[test]
fn testTheMessageLoggerIsGatedOnTheProfilerState() {
    let mut container = create_container();
    container.register("profiler", None).unwrap();

    process(&mut container);

    assert_equals(
        &php_array![Reference::with_behavior(
            "profiler.is_disabled_state_checker",
            InvalidBehavior::Null
        )]
        .into(),
        &listener_arguments(&container).into(),
        "the arguments",
    );
}

#[test]
fn testTheMessageLoggerKeepsCollectingInTestMode() {
    let mut container = create_container();
    container.register("profiler", None).unwrap();
    container.register("test.client", None).unwrap();

    process(&mut container);

    assert_eq!(PhpArray::new(), listener_arguments(&container));
}

#[test]
fn testTheMessageLoggerIsDroppedWhenNothingConsumesIt() {
    let mut container = create_container();

    process(&mut container);

    assert!(!container.has_definition("mailer.message_logger_listener"));
}
