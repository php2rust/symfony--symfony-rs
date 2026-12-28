//! Port of Symfony\Component\Routing\Tests\DependencyInjection\AddExpressionLanguageProvidersPassTest.php.
//!
//! Upstream: symfony/routing Tests/DependencyInjection/AddExpressionLanguageProvidersPassTest.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_routing::dependency_injection::AddExpressionLanguageProvidersPass;
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container
        .add_compiler_pass(
            Pass::new(AddExpressionLanguageProvidersPass::new()),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();

    let definition = Definition::new(Some("stdClass"), PhpArray::new());
    definition.add_tag("routing.expression_language_provider", PhpArray::new());
    definition.set_public(true);
    container
        .set_definition("some_routing_provider", definition)
        .unwrap();
    container
}

fn assert_calls(router: &Definition) {
    let calls = router.method_calls();
    assert_eq!(1, calls.len());
    let call = calls.get(&Key::Int(0)).unwrap().as_array().unwrap().clone();
    assert_eq!(
        Some(&Value::from("addExpressionLanguageProvider")),
        call.get(&Key::Int(0))
    );
    let argument = call
        .get(&Key::Int(1))
        .unwrap()
        .as_array()
        .unwrap()
        .get(&Key::Int(0))
        .unwrap()
        .clone();
    assert!(phpunit_equals(
        &Value::from(Reference::new("some_routing_provider")),
        &argument
    ));
}

#[test]
fn testProcessForRouter() {
    let mut container = container();

    container
        .register("router.default", Some("stdClass"))
        .unwrap()
        .set_public(true);
    container.compile(false).unwrap();

    assert_calls(&container.get_definition("router.default").unwrap());
}

#[test]
fn testProcessForRouterAlias() {
    let mut container = container();

    container
        .register("my_router", Some("stdClass"))
        .unwrap()
        .set_public(true);
    container.set_alias("router.default", "my_router").unwrap();
    container.compile(false).unwrap();

    assert_calls(&container.get_definition("my_router").unwrap());
}
