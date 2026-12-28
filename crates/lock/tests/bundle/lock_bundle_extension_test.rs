//! Port of LockBundleExtensionTest.php and its fixtures. ext-sysvsem is
//! never there, as in [`SemaphoreStore::is_supported`].
//!
//! Upstream: symfony/lock Tests/DependencyInjection/LockBundleExtensionTest.php Tests/DependencyInjection/Fixtures/lock.php Tests/DependencyInjection/Fixtures/lock_advisory.php Tests/DependencyInjection/Fixtures/lock_disabled.php Tests/DependencyInjection/Fixtures/lock_dsn.php Tests/DependencyInjection/Fixtures/lock_empty_resources.php Tests/DependencyInjection/Fixtures/lock_named.php Tests/DependencyInjection/Fixtures/lock_service.php Tests/DependencyInjection/Fixtures/lock_service_and_env.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_lock::bundle::LockBundle;
use php2rs_rustfony_lock::dependency_injection::{LOCK_FACTORY, register_classes};
use php2rs_rustfony_lock::store::{SemaphoreStore, flock_store, semaphore_store};
use symfony_bundle_test::{Passes, container, container_from, registry};
use symfony_dependency_injection::loader::{ConfigArguments, lock};
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};

fn create_container(
    file: impl Fn(&ConfigArguments) -> Result<()> + Send + Sync + 'static,
) -> ContainerBuilder {
    let builder = container(
        &registry(register_classes),
        &php_array!["kernel.debug" => false, "kernel.project_dir" => "/project"],
    )
    .unwrap();
    container_from(
        &[&LockBundle::bundle()],
        builder,
        Passes::ChildDefinitions,
        file,
    )
    .unwrap()
}

/// `$container->loadFromExtension('lock', $config)`.
fn load(config: Option<PhpArray>) -> impl Fn(&ConfigArguments) -> Result<()> + Send + Sync {
    move |file| {
        lock(&file.container)
            .load_from_extension("lock", config.clone())
            .map(|_| ())
    }
}

/// The definition of the store of the factory `lock.$name.factory`, and
/// its id.
fn store(container: &ContainerBuilder, name: &str) -> (String, Definition) {
    let id = format!("lock.{name}.factory");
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

/// Fixtures/lock_named.php
fn lock_named(file: &ConfigArguments) -> Result<()> {
    let mut container = lock(&file.container);
    container.set_parameter("env(REDIS_DSN)", Value::from("redis://paas.com"))?;
    container.load_from_extension(
        "lock",
        Some(php_array![
            "foo" => "semaphore",
            "bar" => "flock",
            "baz" => php_array!["semaphore", "flock"],
            "qux" => "%env(REDIS_DSN)%",
            "corge" => "in-memory",
            "grault" => "mysql:host=localhost;dbname=test",
            "garply" => "null",
            "waldo" => "flock+remove",
        ]),
    )?;
    Ok(())
}

fn reference_ids(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .values()
        .map(|reference| Reference::from_value(reference).unwrap().id().to_owned())
        .collect()
}

/// The arguments with a reference written as `@id`.
fn arguments(definition: &Definition) -> PhpArray {
    definition
        .arguments()
        .iter()
        .map(|(key, value)| {
            let value = Reference::from_value(value)
                .map_or_else(|| value.clone(), |r| Value::from(format!("@{}", r.id())));
            (key.clone(), value)
        })
        .collect()
}

#[test]
fn testDefaultLock() {
    let container = create_container(load(None));

    assert!(container.has_definition("lock.default.factory"));
    let (id, store) = store(&container, "default");

    assert!(!SemaphoreStore::is_supported());
    assert_eq!(".lock.flock.store", id);
    assert_eq!(Some(flock_store::CLASS), store.class().as_deref());
    assert!(store.has_tag("lock.store"));
    let semaphore = container.get_definition(".lock.semaphore.store").unwrap();
    assert!(!semaphore.has_tag("lock.store"));

    let alias = |id: &str| container.get_alias(id).unwrap().to_string();
    assert_eq!("lock.default.factory", alias("lock.factory"));
    assert_eq!("lock.factory", alias(LOCK_FACTORY));
}

#[test]
fn testEmptyResourcesUseTheDefaultStore() {
    let container = create_container(load(Some(php_array!["resources" => PhpArray::new()])));

    assert_eq!(".lock.flock.store", store(&container, "default").0);
}

#[test]
fn testLockFromARootLevelDsn() {
    let container = create_container(|file| {
        file.configurator
            .extension("lock", "redis://example.com", false)
    });

    let (_, store) = store(&container, "default");
    assert_eq!(
        Value::from("redis://example.com"),
        store.argument(0).unwrap()
    );
}

/// An inline definition's class, factory and arguments, for
/// `assertEquals()`.
fn plain_definition(value: &Value) -> Value {
    if let Value::Array(values) = value {
        let values = values.iter();
        return Value::Array(
            values
                .map(|(key, value)| (key.clone(), plain_definition(value)))
                .collect(),
        );
    }
    let Some(definition) = Definition::from_value(value) else {
        return value.clone();
    };
    Value::Array(php_array![
        definition.class().map_or(Value::Null, Value::from),
        definition.factory(),
        plain_definition(&Value::Array(definition.arguments())),
    ])
}

#[test]
fn testNamedLocks() {
    let container = create_container(lock_named);

    let (id, definition) = store(&container, "foo");
    assert_eq!(".lock.semaphore.store", id);
    assert_eq!(Some(semaphore_store::CLASS), definition.class().as_deref());
    assert_eq!(
        Value::from("%kernel.project_dir%"),
        definition.argument(0).unwrap()
    );
    assert!(definition.has_tag("lock.store"));

    let (id, definition) = store(&container, "bar");
    assert_eq!(".lock.flock.store", id);
    assert_eq!(Some(flock_store::CLASS), definition.class().as_deref());
    assert!(definition.has_tag("lock.store"));

    let (_, definition) = store(&container, "baz");
    assert_eq!(
        vec![".lock.semaphore.store", ".lock.flock.store"],
        reference_ids(&definition.argument(0).unwrap())
    );

    let (_, definition) = store(&container, "qux");
    let dsn = definition.argument(0).unwrap().to_php_string().unwrap();
    assert!(dsn.to_string_lossy().contains("REDIS_DSN"));

    for (name, dsn) in [
        ("corge", "in-memory"),
        ("grault", "mysql:host=localhost;dbname=test"),
        ("garply", "null"),
    ] {
        let (_, definition) = store(&container, name);
        assert_eq!(Value::from(dsn), definition.argument(0).unwrap());
    }

    let (id, definition) = store(&container, "waldo");
    assert_eq!(".lock.flock+remove.store", id);
    assert_eq!(Some(flock_store::CLASS), definition.class().as_deref());
    let flock = container.get_definition(".lock.flock.store").unwrap();
    assert_eq!(2, definition.arguments().len());
    assert_eq!(
        plain_definition(&flock.argument(0).unwrap()),
        plain_definition(&definition.argument(0).unwrap())
    );
    assert_eq!(Value::Bool(true), definition.argument(1).unwrap());
    assert!(definition.has_tag("lock.store"));

    assert!(!container.has_alias("lock.factory"));
}

#[test]
fn testLockWithService() {
    let container = create_container(|file| {
        lock(&file.container).register("my_service", Some("Redis"))?;
        load(Some(php_array!["default" => "my_service"]))(file)
    });

    assert_eq!("my_service", connection(&store(&container, "default").1));
}

#[test]
fn testLockWithAdvisoryService() {
    let container = create_container(|file| {
        lock(&file.container).register("my_connection", Some("Doctrine\\DBAL\\Connection"))?;
        let advisory = php_array!["service_id" => "my_connection", "advisory" => true];
        load(Some(php_array![
            "foo" => advisory.clone(),
            "bar" => php_array!["service_id" => "my_connection"],
            "baz" => php_array!["flock", advisory],
        ]))(file)
    });
    let advisory = php_array!["@my_connection", true];

    assert_eq!(advisory, arguments(&store(&container, "foo").1));
    assert_eq!(
        php_array!["@my_connection"],
        arguments(&store(&container, "bar").1)
    );

    let stores = reference_ids(&store(&container, "baz").1.argument(0).unwrap());
    assert_eq!(2, stores.len());
    assert_eq!(".lock.flock.store", stores[0]);
    assert_eq!(
        advisory,
        arguments(&container.get_definition(&stores[1]).unwrap())
    );
}

#[test]
fn testLockWithServiceAndEnv() {
    let container = create_container(|file| {
        lock(&file.container).set_parameter("env(REDIS_DSN)", Value::from("redis://paas.com"))?;
        load(Some(php_array![
            "foo" => "%env(REDIS_DSN)%",
            "bar" => "my_service",
        ]))(file)
    });

    assert!(container.has_definition("lock.foo.factory"));
    assert!(container.has_definition("lock.bar.factory"));
    assert_eq!("my_service", connection(&store(&container, "bar").1));
}

#[test]
fn testLockFactoriesAreTagged() {
    let container = create_container(lock_named);

    for name in ["foo", "bar", "baz", "qux", "corge", "grault", "garply"] {
        let factory = container
            .get_definition(&format!("lock.{name}.factory"))
            .unwrap();
        assert_eq!(
            php_array![php_array!["name" => name]],
            factory.tag("lock.factory")
        );
    }
}

#[test]
fn testLockDisabled() {
    let container = create_container(load(Some(php_array!["enabled" => false])));

    for id in [
        "lock.factory.abstract",
        "lock.default.factory",
        "serializer.normalizer.lock_key",
    ] {
        assert!(!container.has_definition(id), "{id}");
    }
}
