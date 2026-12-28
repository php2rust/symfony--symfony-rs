//! Port of Symfony\Component\Routing\Tests\DependencyInjection\RoutingControllerPassTest.php.
//!
//! Upstream: symfony/routing Tests/DependencyInjection/RoutingControllerPassTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_routing::dependency_injection::RoutingControllerPass;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition};

const NS: &str = "Symfony\\Component\\Routing\\Tests\\DependencyInjection\\";

fn c(short: &str) -> String {
    format!("{NS}{short}")
}

fn argument_0(container: &ContainerBuilder) -> Value {
    container
        .get_definition("routing.loader.attribute.services")
        .unwrap()
        .argument(0)
        .unwrap()
}

#[test]
fn testProcessInjectsTaggedControllerClassesOrderedAndUnique() {
    let mut container = ContainerBuilder::new();
    container.set_parameter("ctrl_a.class", c("CtrlA")).unwrap();

    container
        .register("routing.loader.attribute.services", Some("stdClass"))
        .unwrap()
        .set_arguments(PhpArray::list([Value::Null]));

    container
        .register("ctrl_a", Some("%ctrl_a.class%"))
        .unwrap()
        .add_tag("routing.controller", php_array!["priority" => 10]);
    container
        .register("ctrl_b", Some(&c("CtrlB")))
        .unwrap()
        .add_tag("routing.controller", php_array!["priority" => 20]);
    container
        .register("ctrl_c", Some(&c("CtrlC")))
        .unwrap()
        .add_tag("routing.controller", php_array!["priority" => -5]);

    RoutingControllerPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(
        Value::Array(php_array![c("CtrlB"), c("CtrlA"), c("CtrlC")]),
        argument_0(&container)
    );
}

#[test]
fn testProcessWithNoTaggedControllersSetsEmptyList() {
    let mut container = ContainerBuilder::new();

    let loader_def = Definition::new(Some("stdClass"), PhpArray::new());
    loader_def.set_arguments(PhpArray::list([Value::Array(php_array!["preexisting"])]));
    container
        .set_definition("routing.loader.attribute.services", loader_def)
        .unwrap();

    RoutingControllerPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(Value::Array(PhpArray::new()), argument_0(&container));
}
