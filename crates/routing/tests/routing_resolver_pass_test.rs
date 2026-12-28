//! Port of Symfony\Component\Routing\Tests\DependencyInjection\RoutingResolverPassTest.php.
//!
//! Upstream: symfony/routing Tests/DependencyInjection/RoutingResolverPassTest.php

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_routing::dependency_injection::RoutingResolverPass;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference};

const LOADER_RESOLVER: &str = "Symfony\\Component\\Config\\Loader\\LoaderResolver";

/// `['addLoader', [new Reference($id)]]`.
fn add_loader(id: &str) -> Value {
    Value::Array(PhpArray::list([
        Value::from("addLoader"),
        Value::Array(PhpArray::list([Value::from(Reference::new(id))])),
    ]))
}

#[test]
fn testProcess() {
    let mut container = ContainerBuilder::new();
    container
        .register("routing.resolver", Some(LOADER_RESOLVER))
        .unwrap();
    container
        .register("loader1", None)
        .unwrap()
        .add_tag("routing.loader", PhpArray::new());
    container
        .register("loader2", None)
        .unwrap()
        .add_tag("routing.loader", PhpArray::new());

    RoutingResolverPass::new().process(&mut container).unwrap();

    // assertEquals: the references compare by value.
    assert!(phpunit_equals(
        &Value::Array(PhpArray::list([
            add_loader("loader1"),
            add_loader("loader2")
        ])),
        &Value::Array(
            container
                .get_definition("routing.resolver")
                .unwrap()
                .method_calls()
        ),
    ));
}
