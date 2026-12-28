//! Port of DefaultLockFactoryPassTest.php.
//!
//! Upstream: symfony/rate-limiter Tests/DependencyInjection/DefaultLockFactoryPassTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_rate_limiter_dependency_injection::DefaultLockFactoryPass;
use symfony_dependency_injection::compiler::CompilerPassInterface as _;
use symfony_dependency_injection::{Alias, ContainerBuilder, Definition, Reference};
use symfony_lock::dependency_injection::LOCK_FACTORY;
use symfony_rate_limiter::service_object::RATE_LIMITER_FACTORY;

const LOCK_FACTORIES: &str = ".rate_limiter.lock_factories";

/// `$this->createContainer($withDefaultFactory)` with `limiter.foo`, whose
/// lock factory is required by `$requiredBy`.
fn create_container(with_default_factory: bool, required_by: Value) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container
        .register("limiter", Some(RATE_LIMITER_FACTORY))
        .unwrap()
        .set_abstract(true)
        .set_arguments(php_array![Value::Null, Value::Null, Value::Null]);
    if with_default_factory {
        container
            .register("lock.default.factory", Some(LOCK_FACTORY))
            .unwrap();
        container
            .set_alias("lock.factory", Alias::new("lock.default.factory", false))
            .unwrap();
    }
    container
        .set_definition("limiter.foo", Definition::child("limiter"))
        .unwrap();
    let factories: PhpArray = php_array!["limiter.foo" => php_array![2, required_by]];
    container
        .set_parameter(LOCK_FACTORIES, Value::Array(factories))
        .unwrap();
    container
}

#[test]
fn testTheDefaultFactoryIsWiredWhenItIsRegistered() {
    let mut container = create_container(true, Value::Null);

    DefaultLockFactoryPass.process(&mut container).unwrap();

    let limiter = container.get_definition("limiter.foo").unwrap();
    let argument = limiter.argument(2).unwrap();
    assert_eq!(
        "lock.factory",
        Reference::from_value(&argument).unwrap().id()
    );
    assert!(!container.has_parameter(LOCK_FACTORIES));
}

#[test]
fn testTheAutomaticFactoryIsSkippedWhenNoneIsRegistered() {
    let mut container = create_container(false, Value::Null);

    DefaultLockFactoryPass.process(&mut container).unwrap();

    let limiter = container.get_definition("limiter.foo").unwrap();
    assert_eq!(
        "Symfony\\Component\\DependencyInjection\\Exception\\OutOfBoundsException",
        limiter.argument(2).unwrap_err().class()
    );
}

#[test]
fn testTheRequiredFactoryThrowsWhenNoneIsRegistered() {
    let mut container = create_container(false, Value::from("Rate limiter \"foo\""));

    let e = DefaultLockFactoryPass.process(&mut container).unwrap_err();

    assert_eq!(
        "Symfony\\Component\\DependencyInjection\\Exception\\LogicException",
        e.class()
    );
    assert_eq!(
        "Rate limiter \"foo\" requires the Lock component to be configured.",
        e.message()
    );
}
