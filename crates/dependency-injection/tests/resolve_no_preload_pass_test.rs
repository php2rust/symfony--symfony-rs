//! Tests/Compiler/ResolveNoPreloadPassTest.php at
//! symfony/dependency-injection 7e8d8611. Names and assertions are
//! PHPUnit's.
//!
//! Upstream: symfony/dependency-injection Tests/Compiler/ResolveNoPreloadPassTest.php

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_dependency_injection::compiler::{CompilerPassInterface, ResolveNoPreloadPass};
use php2rs_rustfony_dependency_injection::{ContainerBuilder, Reference};

#[test]
fn testProcess() {
    let mut container = ContainerBuilder::new();

    container
        .register("entry_point", None)
        .unwrap()
        .set_public(true)
        .add_argument(Reference::new("preloaded"))
        .add_argument(Reference::new("not_preloaded"));

    container
        .register("preloaded", None)
        .unwrap()
        .add_argument(Reference::new("preloaded_dep"))
        .add_argument(Reference::new("common_dep"));

    container
        .register("not_preloaded", None)
        .unwrap()
        .set_public(true)
        .add_tag("container.no_preload", PhpArray::new())
        .add_argument(Reference::new("not_preloaded_dep"))
        .add_argument(Reference::new("common_dep"));

    container.register("preloaded_dep", None).unwrap();
    container.register("not_preloaded_dep", None).unwrap();
    container.register("common_dep", None).unwrap();

    ResolveNoPreloadPass::new().process(&mut container).unwrap();

    let has = |id: &str| {
        container
            .get_definition(id)
            .unwrap()
            .has_tag("container.no_preload")
    };
    assert!(!has("entry_point"));
    assert!(!has("preloaded"));
    assert!(!has("preloaded_dep"));
    assert!(!has("common_dep"));
    assert!(has("not_preloaded"));
    assert!(has("not_preloaded_dep"));
}

/// Upstream counts the frames of `debug_backtrace()` in `getDefinition()`;
/// here the chain is walked on a stack too small for a frame per service.
#[test]
fn testProcessLongChainOfPrivateServices() {
    const LENGTH: usize = 1000;

    let walk = std::thread::Builder::new()
        .stack_size(512 * 1024)
        .spawn(|| {
            let mut container = ContainerBuilder::new();
            container
                .register("entry_point", None)
                .unwrap()
                .set_public(true)
                .add_argument(Reference::new("dep_1"));
            for i in 1..LENGTH {
                container
                    .register(&format!("dep_{i}"), None)
                    .unwrap()
                    .add_argument(Reference::new(format!("dep_{}", i + 1)));
            }
            container.register("dep_1000", None).unwrap();

            ResolveNoPreloadPass::new().process(&mut container).unwrap();

            container
                .get_definition("dep_1000")
                .unwrap()
                .has_tag("container.no_preload")
        })
        .unwrap();
    assert!(!walk.join().unwrap());
}
