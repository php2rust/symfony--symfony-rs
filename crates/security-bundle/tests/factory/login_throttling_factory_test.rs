//! Port of `Tests/DependencyInjection/Security/Factory/LoginThrottlingFactoryTest.php`.
//!
//! The Lock component is part of this port, so `skipIfLockIsNotInstalled()`
//! never skips.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/Security/Factory/LoginThrottlingFactoryTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::dependency_injection::security::factory::{
    AuthenticatorFactoryInterface, LoginThrottlingFactory,
};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, ResolveChildDefinitionsPass, ResolveInvalidReferencesPass,
    ResolveReferencesToAliasesPass,
};
use symfony_dependency_injection::reference::Reference;
use symfony_dependency_injection::{Alias, ContainerBuilder, Definition};

use super::process_config;

/// `LockFactory::class`.
const LOCK_FACTORY: &str = "Symfony\\Component\\Lock\\LockFactory";

/// `(string) $container->getDefinition($id)->getArgument(2)`, or `None`
/// for `null`.
fn lock_argument(container: &ContainerBuilder, id: &str) -> Option<String> {
    let argument = container.get_definition(id).unwrap().argument(2).unwrap();
    if argument.is_null() {
        return None;
    }
    Some(Reference::from_value(&argument).unwrap().id().to_owned())
}

/// `createContainer($withLockFactory)`.
fn create_container(with_lock_factory: bool) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_parameter("kernel.secret", "s3cr3t").unwrap();
    let limiter = Definition::with_class("Symfony\\Component\\RateLimiter\\RateLimiterFactory");
    limiter
        .set_abstract(true)
        .set_arguments(php_array![Value::Null, Value::Null, Value::Null]);
    container.set_definition("limiter", limiter).unwrap();
    let listener = Definition::with_class(
        "Symfony\\Component\\Security\\Http\\EventListener\\LoginThrottlingListener",
    );
    listener
        .set_abstract(true)
        .set_arguments(php_array![Value::Null, Value::Null, Value::Null]);
    container
        .set_definition("security.listener.login_throttling", listener)
        .unwrap();
    container.register("cache.rate_limiter", None).unwrap();

    if with_lock_factory {
        container
            .register("lock.default.factory", Some(LOCK_FACTORY))
            .unwrap();
        container
            .set_alias("lock.factory", Alias::new("lock.default.factory", false))
            .unwrap();
    }

    container
}

/// `createAuthenticator($container, $config)`.
fn create_authenticator(container: &mut ContainerBuilder, config: PhpArray) {
    let factory = LoginThrottlingFactory;
    let config = process_config(&factory, "login_throttling", config);
    factory
        .create_authenticator(container, "main", &config, Some("user_provider"))
        .unwrap();
}

/// `resolveDefinitions($container)`.
fn resolve_definitions(container: &mut ContainerBuilder) {
    ResolveChildDefinitionsPass::new()
        .process(container)
        .unwrap();
    ResolveReferencesToAliasesPass::new()
        .process(container)
        .unwrap();
    ResolveInvalidReferencesPass::new()
        .process(container)
        .unwrap();
}

#[test]
fn testTheDefaultLockFactoryIsUsedWhenItIsAvailable() {
    let mut container = create_container(true);
    create_authenticator(&mut container, PhpArray::new());
    resolve_definitions(&mut container);

    assert_eq!(
        lock_argument(&container, "limiter._login_local_main").as_deref(),
        Some("lock.default.factory")
    );
    assert_eq!(
        lock_argument(&container, "limiter._login_global_main").as_deref(),
        Some("lock.default.factory")
    );
}

#[test]
fn testNoLockIsUsedWhenTheDefaultLockFactoryIsNotAvailable() {
    let mut container = create_container(false);
    create_authenticator(&mut container, PhpArray::new());
    resolve_definitions(&mut container);

    assert_eq!(lock_argument(&container, "limiter._login_local_main"), None);
    assert_eq!(
        lock_argument(&container, "limiter._login_global_main"),
        None
    );
}

#[test]
fn testLockingCanBeTurnedOff() {
    let mut container = create_container(true);
    create_authenticator(&mut container, php_array!["lock_factory" => Value::Null]);
    resolve_definitions(&mut container);

    assert_eq!(lock_argument(&container, "limiter._login_local_main"), None);
    assert_eq!(
        lock_argument(&container, "limiter._login_global_main"),
        None
    );
}

#[test]
fn testAnExplicitLockFactoryIsUsed() {
    let mut container = create_container(true);
    container
        .register("app.lock_factory", Some(LOCK_FACTORY))
        .unwrap();
    create_authenticator(
        &mut container,
        php_array!["lock_factory" => "app.lock_factory"],
    );
    resolve_definitions(&mut container);

    assert_eq!(
        lock_argument(&container, "limiter._login_local_main").as_deref(),
        Some("app.lock_factory")
    );
    assert_eq!(
        lock_argument(&container, "limiter._login_global_main").as_deref(),
        Some("app.lock_factory")
    );
}
