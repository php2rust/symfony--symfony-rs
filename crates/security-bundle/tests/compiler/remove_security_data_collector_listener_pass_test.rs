//! Port of `Tests/DependencyInjection/Compiler/RemoveSecurityDataCollectorListenerPassTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/Compiler/RemoveSecurityDataCollectorListenerPassTest.php

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_security_bundle::dependency_injection::compiler::RemoveSecurityDataCollectorListenerPass;
use symfony_dependency_injection::compiler::CompilerPassInterface as _;
use symfony_dependency_injection::{ContainerBuilder, Definition};

/// A container with the listener of the data collector.
fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container
        .set_definition(
            "data_collector.security.listener",
            Definition::new(
                Some(
                    "Symfony\\Bundle\\SecurityBundle\\DataCollector\\EventListener\\SecurityDataCollectorListener",
                ),
                PhpArray::new(),
            ),
        )
        .unwrap();
    container
}

#[test]
fn testListenerIsRemovedWhenTheProfilerIsNotEnabled() {
    let mut container = container();

    RemoveSecurityDataCollectorListenerPass::new()
        .process(&mut container)
        .unwrap();

    assert!(!container.has_definition("data_collector.security.listener"));
}

#[test]
fn testListenerIsKeptWhenTheProfilerIsEnabled() {
    let mut container = container();
    container
        .set_definition(
            "profiler",
            Definition::new(
                Some("Symfony\\Component\\HttpKernel\\Profiler\\Profiler"),
                PhpArray::new(),
            ),
        )
        .unwrap();

    RemoveSecurityDataCollectorListenerPass::new()
        .process(&mut container)
        .unwrap();

    assert!(container.has_definition("data_collector.security.listener"));
}
