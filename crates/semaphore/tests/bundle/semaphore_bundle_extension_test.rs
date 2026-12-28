//! Port of SemaphoreBundleExtensionTest.php and its fixtures.
//!
//! Upstream: symfony/semaphore Tests/DependencyInjection/SemaphoreBundleExtensionTest.php Tests/DependencyInjection/Fixtures/semaphore.php Tests/DependencyInjection/Fixtures/semaphore_disabled.php Tests/DependencyInjection/Fixtures/semaphore_dsn.php Tests/DependencyInjection/Fixtures/semaphore_enabled.php Tests/DependencyInjection/Fixtures/semaphore_lock.php Tests/DependencyInjection/Fixtures/semaphore_lock_named.php Tests/DependencyInjection/Fixtures/semaphore_named.php Tests/DependencyInjection/Fixtures/semaphore_service.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_semaphore::bundle::SemaphoreBundle;
use php2rs_rustfony_semaphore::bundle::services::{
    SEMAPHORE_FACTORY, STORE_FACTORY, register_classes,
};
use symfony_bundle_test::{Passes, container, container_from, registry};
use symfony_dependency_injection::loader::{ConfigArguments, lock};
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};

fn create_container(
    file: impl Fn(&ConfigArguments) -> Result<()> + Send + Sync + 'static,
) -> ContainerBuilder {
    let builder = container(
        &registry(register_classes),
        &php_array!["kernel.debug" => false],
    )
    .unwrap();
    container_from(&[&SemaphoreBundle::bundle()], builder, Passes::None, file).unwrap()
}

/// `$container->loadFromExtension('semaphore', $config)`.
fn load(config: Option<PhpArray>) -> impl Fn(&ConfigArguments) -> Result<()> + Send + Sync {
    move |file| {
        lock(&file.container)
            .load_from_extension("semaphore", config.clone())
            .map(|_| ())
    }
}

/// The definition of the store of the factory `semaphore.$name.factory`, and
/// its id.
fn store(container: &ContainerBuilder, name: &str) -> (String, Definition) {
    let id = format!("semaphore.{name}.factory");
    let store = container.get_definition(&id).unwrap().argument(0).unwrap();
    let id = Reference::from_value(&store).unwrap().id().to_owned();
    let definition = container.get_definition(&id).unwrap();
    (id, definition)
}

/// The id of the reference that a store has as its connection.
fn connection(store: &Definition) -> String {
    let connection = store.argument(0).unwrap();
    Reference::from_value(&connection).unwrap().id().to_owned()
}

fn assert_store_factory(store: &Definition) {
    assert_eq!(
        Value::Array(php_array![STORE_FACTORY, "createStore"]),
        store.factory()
    );
}

#[test]
fn testDefaultSemaphore() {
    let container = create_container(load(Some(php_array!["default" => "redis://localhost"])));

    let (_, store) = store(&container, "default");
    assert_store_factory(&store);
    assert_eq!(Value::from("redis://localhost"), store.argument(0).unwrap());

    let alias = |id: &str| container.get_alias(id).unwrap().to_string();
    assert_eq!("semaphore.default.factory", alias("semaphore.factory"));
    assert_eq!("semaphore.factory", alias(SEMAPHORE_FACTORY));
}

#[test]
fn testSemaphoreFromARootLevelDsn() {
    let container = create_container(|file| {
        file.configurator
            .extension("semaphore", "redis://example.com", false)
    });

    let (_, store) = store(&container, "default");
    assert_store_factory(&store);
    assert_eq!(
        Value::from("redis://example.com"),
        store.argument(0).unwrap()
    );
}

#[test]
fn testNamedSemaphores() {
    let container = create_container(|file| {
        lock(&file.container).set_parameter("env(REDIS_DSN)", Value::from("redis://paas.com"))?;
        load(Some(php_array![
            "foo" => "redis://paas.com",
            "qux" => "%env(REDIS_DSN)%",
        ]))(file)
    });

    let (_, foo) = store(&container, "foo");
    assert_eq!(Value::from("redis://paas.com"), foo.argument(0).unwrap());

    let (_, qux) = store(&container, "qux");
    let dsn = qux.argument(0).unwrap().to_php_string().unwrap();
    assert!(dsn.to_string_lossy().contains("REDIS_DSN"));

    assert!(!container.has_alias("semaphore.factory"));
}

#[test]
fn testSemaphoreWithService() {
    let container = create_container(|file| {
        lock(&file.container).register("my_service", Some("Redis"))?;
        load(Some(php_array!["default" => "my_service"]))(file)
    });

    assert_eq!("my_service", connection(&store(&container, "default").1));
}

#[test]
fn testSemaphoreWithLock() {
    let container = create_container(load(Some(php_array!["default" => "lock://"])));

    let (_, store) = store(&container, "default");
    assert_store_factory(&store);
    assert_eq!("lock.default.factory", connection(&store));
}

#[test]
fn testSemaphoreWithNamedLock() {
    let container = create_container(load(Some(php_array![
        "default" => "lock://",
        "bar" => "lock://foo",
    ])));

    for (name, factory) in [
        ("default", "lock.default.factory"),
        ("bar", "lock.foo.factory"),
    ] {
        let (_, store) = store(&container, name);
        assert_store_factory(&store);
        assert_eq!(factory, connection(&store));
    }
}

#[test]
fn testSemaphoreEnabledByDefault() {
    let container = create_container(load(None));

    assert!(container.has_definition("semaphore.factory.abstract"));
    assert!(!container.has_definition("semaphore.default.factory"));
}

#[test]
fn testSemaphoreDisabled() {
    let container = create_container(load(Some(php_array!["enabled" => false])));

    assert!(!container.has_definition("semaphore.factory.abstract"));
    assert!(!container.has_definition("serializer.normalizer.semaphore_key"));
}
