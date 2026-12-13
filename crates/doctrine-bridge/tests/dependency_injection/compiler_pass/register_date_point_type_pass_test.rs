//! Port of Symfony\Bridge\Doctrine\Tests\DependencyInjection\CompilerPass\RegisterDatePointTypePassTest.
//!
//! `class_exists(DatePoint::class)` is true in the upstream test run:
//! the container's class registry declares the class here.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Tests/DependencyInjection/CompilerPass/RegisterDatePointTypePassTest.php

use std::sync::Arc;

use php_value::{Value, php_array};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_doctrine_bridge::dependency_injection::compiler_pass::RegisterDatePointTypePass;

#[test]
fn testRegistered() {
    let mut container = ContainerBuilder::new();
    let mut classes = ClassRegistry::new();
    classes.add_class(ClassMetadata::class("Symfony\\Component\\Clock\\DatePoint"));
    container.set_class_registry(Arc::new(classes));
    container
        .set_parameter(
            "doctrine.dbal.connection_factory.types",
            Value::from(php_array!["foo" => "bar"]),
        )
        .unwrap();
    RegisterDatePointTypePass::new()
        .process(&mut container)
        .unwrap();

    let expected = Value::from(php_array![
        "foo" => "bar",
        "date_point" => php_array!["class" => "Symfony\\Bridge\\Doctrine\\Types\\DatePointType"],
        "day_point" => php_array!["class" => "Symfony\\Bridge\\Doctrine\\Types\\DayPointType"],
        "time_point" => php_array!["class" => "Symfony\\Bridge\\Doctrine\\Types\\TimePointType"],
    ]);
    assert_eq!(
        expected,
        container
            .get_parameter("doctrine.dbal.connection_factory.types")
            .unwrap()
    );
}
