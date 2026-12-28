//! Port of Symfony\Bridge\Doctrine\Tests\DependencyInjection\CompilerPass\RegisterUidTypePassTest.
//!
//! `class_exists(AbstractUid::class)` is true in the upstream test run:
//! the container's class registry declares the class here.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Tests/DependencyInjection/CompilerPass/RegisterUidTypePassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_doctrine_bridge::dependency_injection::compiler_pass::RegisterUidTypePass;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;

/// A container whose classes include symfony/uid's `AbstractUid`.
fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    let mut classes = ClassRegistry::new();
    classes.add_class(ClassMetadata::class("Symfony\\Component\\Uid\\AbstractUid"));
    container.set_class_registry(Arc::new(classes));
    container
}

#[test]
fn testRegistered() {
    let mut container = container();
    container
        .set_parameter(
            "doctrine.dbal.connection_factory.types",
            Value::from(php_array!["foo" => "bar"]),
        )
        .unwrap();
    RegisterUidTypePass::new().process(&mut container).unwrap();

    let expected = Value::from(php_array![
        "foo" => "bar",
        "uuid" => php_array!["class" => "Symfony\\Bridge\\Doctrine\\Types\\UuidType"],
        "ulid" => php_array!["class" => "Symfony\\Bridge\\Doctrine\\Types\\UlidType"],
    ]);
    assert_eq!(
        expected,
        container
            .get_parameter("doctrine.dbal.connection_factory.types")
            .unwrap()
    );
}

#[test]
fn testRegisteredDontFail() {
    let mut container = container();
    RegisterUidTypePass::new().process(&mut container).unwrap();
}
