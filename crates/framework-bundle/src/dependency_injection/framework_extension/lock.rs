//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension.php:
//! `registerLockConfiguration()`, `registerSemaphoreConfiguration()` and
//! `registerRateLimiterConfiguration()`.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/FrameworkExtension.php

use php_value::array::Key;
use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::container_builder::EnvFormat;
use symfony_dependency_injection::{Alias, ContainerBuilder, Definition, Error, Reference, Result};

use super::php::{array, get, string};
use super::{Ctx, FrameworkExtension};

const DENORMALIZER_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface";
const LOCK_FACTORY: &str = "Symfony\\Component\\Lock\\LockFactory";
const LOCK_INTERFACE: &str = "Symfony\\Component\\Lock\\LockInterface";
const LOCK_KEY_NORMALIZER: &str = "Symfony\\Component\\Lock\\Serializer\\LockKeyNormalizer";
const PERSISTING_STORE_INTERFACE: &str = "Symfony\\Component\\Lock\\PersistingStoreInterface";
const STORE_FACTORY: &str = "Symfony\\Component\\Lock\\Store\\StoreFactory";
const SEMAPHORE: &str = "Symfony\\Component\\Semaphore\\Semaphore";
const SEMAPHORE_FACTORY: &str = "Symfony\\Component\\Semaphore\\SemaphoreFactory";
const SEMAPHORE_KEY_NORMALIZER: &str =
    "Symfony\\Component\\Semaphore\\Serializer\\SemaphoreKeyNormalizer";
const SEMAPHORE_STORE_INTERFACE: &str = "Symfony\\Component\\Semaphore\\PersistingStoreInterface";
const SEMAPHORE_STORE_FACTORY: &str = "Symfony\\Component\\Semaphore\\Store\\StoreFactory";
const SEMAPHORE_LOCK_STORE: &str = "Symfony\\Component\\Semaphore\\Store\\LockStore";
const CACHE_STORAGE: &str = "Symfony\\Component\\RateLimiter\\Storage\\CacheStorage";
const COMPOUND_RATE_LIMITER_FACTORY: &str =
    "Symfony\\Component\\RateLimiter\\CompoundRateLimiterFactory";
const RATE_LIMITER_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\RateLimiter\\RateLimiterFactoryInterface";

/// `$container->resolveEnvPlaceholders($value, null, $usedEnvs)` as a
/// string.
fn resolve(c: &mut ContainerBuilder, value: &Value, used_envs: &mut Vec<String>) -> Result<String> {
    Ok(string(&c.resolve_env_placeholders(
        value.clone(),
        &EnvFormat::Placeholder,
        Some(used_envs),
    )?))
}

/// `registerLockConfiguration($config, $container, $loader)`.
pub(super) fn register_lock_configuration(config: &PhpArray, ctx: &Ctx) -> Result<()> {
    ctx.load("lock.php")?;

    let mut c = ctx.c();
    // BC layer Lock < 7.4
    if !ctx.classes.interface_exists(DENORMALIZER_INTERFACE)
        || !ctx.classes.class_exists(LOCK_KEY_NORMALIZER)
    {
        c.remove_definition("serializer.normalizer.lock_key");
    }

    for (resource_name, resource_stores) in array(config, "resources").iter() {
        if !resource_stores.is_truthy() {
            continue;
        }
        let resource_name = key(resource_name);
        let resource_stores_array = resource_stores.as_array().cloned().unwrap_or_default();

        // Generate stores
        let mut store_definitions = Vec::new();
        let mut store_definition_id = String::new();
        for resource_store in resource_stores_array.values() {
            let text = string(resource_store);
            if matches!(resource_store, Value::String(_))
                && matches!(text.as_str(), "flock" | "semaphore")
            {
                store_definition_id = format!(".lock.{text}.store");
                store_definitions.push(Value::from(Reference::new(store_definition_id.as_str())));
                c.get_definition(&store_definition_id)?
                    .add_tag("lock.store", PhpArray::new());
                continue;
            }
            let mut used_envs = Vec::new();
            let store_dsn = c.resolve_env_placeholders(
                resource_store.clone(),
                &EnvFormat::Placeholder,
                Some(&mut used_envs),
            )?;
            let resource_store = if used_envs.is_empty()
                && !text.contains(':')
                && !matches!(text.as_str(), "flock" | "semaphore" | "in-memory" | "null")
            {
                Value::from(Reference::new(text.as_str()))
            } else {
                resource_store.clone()
            };
            let store_definition =
                Definition::new(Some(PERSISTING_STORE_INTERFACE), PhpArray::new());
            store_definition
                .set_factory(php_array![STORE_FACTORY, "createStore"])
                .set_arguments(php_array![resource_store])
                .add_tag("lock.store", PhpArray::new());

            store_definition_id = format!(
                ".lock.{resource_name}.store.{}",
                ContainerBuilder::hash(&store_dsn)
            );
            c.set_definition(&store_definition_id, store_definition)?;

            store_definitions.push(Value::from(Reference::new(store_definition_id.as_str())));
        }

        // Wrap array of stores with CombinedStore
        if store_definitions.len() > 1 {
            let combined_definition = Definition::child("lock.store.combined.abstract");
            combined_definition
                .replace_argument(0, Value::Array(PhpArray::list(store_definitions)))?;
            store_definition_id = format!(
                ".lock.{resource_name}.store.{}",
                ContainerBuilder::hash(resource_stores)
            );
            c.set_definition(&store_definition_id, combined_definition)?;
        }

        // Generate factories for each resource
        let factory_definition = Definition::child("lock.factory.abstract");
        factory_definition.replace_argument(0, Reference::new(store_definition_id.as_str()))?;
        c.set_definition(&format!("lock.{resource_name}.factory"), factory_definition)?;

        // provide alias for default resource
        if "default" == resource_name {
            c.set_alias(
                "lock.factory",
                Alias::new(format!("lock.{resource_name}.factory"), false),
            )?;
            c.set_alias(LOCK_FACTORY, Alias::new("lock.factory", false))?;
        } else {
            c.register_alias_for_argument(
                &format!("lock.{resource_name}.factory"),
                LOCK_FACTORY,
                Some(&format!("{resource_name}.lock.factory")),
                Some(&resource_name),
            )?;
        }
    }
    Ok(())
}

/// `registerSemaphoreConfiguration($config, $container, $loader)`.
pub(super) fn register_semaphore_configuration(config: &PhpArray, ctx: &Ctx) -> Result<()> {
    if !ctx.classes.class_exists(SEMAPHORE) {
        return Err(Error::logic(
            "Semaphore support cannot be enabled as the Semaphore component is not installed. Try running \"composer require symfony/semaphore\".",
        ));
    }

    ctx.load("semaphore.php")?;

    let mut c = ctx.c();
    // BC layer Semaphore < 7.4
    if !ctx.classes.interface_exists(DENORMALIZER_INTERFACE)
        || !ctx.classes.class_exists(SEMAPHORE_KEY_NORMALIZER)
    {
        c.remove_definition("serializer.normalizer.semaphore_key");
    }

    // $usedEnvs is not reset between the resources: once a DSN used an env
    // var, the later ones are kept as they are.
    let mut used_envs = Vec::new();
    for (resource_name, resource_store) in array(config, "resources").iter() {
        let resource_name = key(resource_name);
        let store_dsn = resolve(&mut c, resource_store, &mut used_envs)?;

        if store_dsn.starts_with("lock://") && !ctx.classes.class_exists(SEMAPHORE_LOCK_STORE) {
            return Err(Error::logic(
                "Cannot use a lock store as the installed version of the Semaphore component does not support it. Try running \"composer require symfony/semaphore:^8.1\".",
            ));
        }

        let store_definition = Definition::new(Some(SEMAPHORE_STORE_INTERFACE), PhpArray::new());
        store_definition.set_factory(php_array![SEMAPHORE_STORE_FACTORY, "createStore"]);
        let text = string(resource_store);
        let argument = if !used_envs.is_empty() {
            resource_store.clone()
        } else if let Some(lock) = store_dsn.strip_prefix("lock://") {
            // substr($storeDsn, 7) ?: 'default'
            let lock = if lock.is_empty() || lock == "0" {
                "default"
            } else {
                lock
            };
            Value::from(Reference::new(format!("lock.{lock}.factory")))
        } else if !text.contains("://") {
            Value::from(Reference::new(text.as_str()))
        } else {
            resource_store.clone()
        };
        store_definition.set_arguments(php_array![argument]);

        let store_definition_id = format!(
            ".semaphore.{resource_name}.store.{}",
            ContainerBuilder::hash(&Value::from(store_dsn.as_str()))
        );
        c.set_definition(&store_definition_id, store_definition)?;

        // Generate factories for each resource
        let factory_definition = Definition::child("semaphore.factory.abstract");
        factory_definition.replace_argument(0, Reference::new(store_definition_id.as_str()))?;
        c.set_definition(
            &format!("semaphore.{resource_name}.factory"),
            factory_definition,
        )?;

        // The Semaphore definition upstream makes here is never added to
        // the container: nothing to port.

        // provide alias for default resource
        if "default" == resource_name {
            c.set_alias(
                "semaphore.factory",
                Alias::new(format!("semaphore.{resource_name}.factory"), false),
            )?;
            c.set_alias(SEMAPHORE_FACTORY, Alias::new("semaphore.factory", false))?;
        } else {
            c.register_alias_for_argument(
                &format!("semaphore.{resource_name}.factory"),
                SEMAPHORE_FACTORY,
                Some(&format!("{resource_name}.semaphore.factory")),
                Some(&resource_name),
            )?;
        }
    }
    Ok(())
}

impl FrameworkExtension {
    /// `registerRateLimiterConfiguration($config, $container, $loader)`.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    pub(super) fn register_rate_limiter_configuration(
        &self,
        config: &PhpArray,
        ctx: &Ctx,
    ) -> Result<()> {
        ctx.load("rate_limiter.php")?;

        let mut c = ctx.c();
        let mut limiters: Vec<String> = Vec::new();
        let mut compound_limiters: Vec<(String, PhpArray)> = Vec::new();

        for (name, limiter_config) in array(config, "limiters").iter() {
            let name = key(name);
            let mut limiter_config = limiter_config.as_array().cloned().unwrap_or_default();
            if matches!(get(&limiter_config, "policy"), Value::String(s) if s.as_bytes() == b"compound")
            {
                compound_limiters.push((name, limiter_config));

                continue;
            }

            limiter_config.remove(&Key::from("limiters"));

            limiters.push(name.clone());

            // default configuration (when used by other DI extensions)
            limiter_config.union(&php_array![
                "lock_factory" => "lock.factory",
                "cache_pool" => "cache.rate_limiter",
            ]);

            let limiter_id = format!("limiter.{name}");
            let limiter = c.set_definition(&limiter_id, Definition::child("limiter"))?;
            limiter.add_tag("rate_limiter", php_array!["name" => name.as_str()]);

            if matches!(get(&limiter_config, "lock_factory"), Value::String(s) if s.as_bytes() == b"auto")
            {
                limiter_config.insert(
                    "lock_factory",
                    if c.has_alias("lock.factory") {
                        Value::from("lock.factory")
                    } else {
                        Value::Null
                    },
                );
            }

            let lock_factory = get(&limiter_config, "lock_factory").clone();
            if !lock_factory.is_null() {
                if !ctx.classes.interface_exists(LOCK_INTERFACE) {
                    return Err(Error::logic(format!(
                        "Rate limiter \"{name}\" requires the Lock component to be installed. Try running \"composer require symfony/lock\"."
                    )));
                }

                if !self.is_initialized_config_enabled("lock")? {
                    return Err(Error::logic(format!(
                        "Rate limiter \"{name}\" requires the Lock component to be configured."
                    )));
                }

                limiter.replace_argument(2, Reference::new(string(&lock_factory)))?;
            }
            limiter_config.remove(&Key::from("lock_factory"));

            let storage_id = match get(&limiter_config, "storage_service") {
                Value::Null => {
                    let storage_id = format!("limiter.storage.{name}");
                    c.register(&storage_id, Some(CACHE_STORAGE))?
                        .add_argument(Reference::new(string(get(&limiter_config, "cache_pool"))));
                    storage_id
                }
                storage_service => string(storage_service),
            };

            limiter.replace_argument(1, Reference::new(storage_id))?;
            limiter_config.remove(&Key::from("storage_service"));
            limiter_config.remove(&Key::from("cache_pool"));

            limiter_config.insert("id", Value::from(name.as_str()));
            limiter.replace_argument(0, Value::Array(limiter_config))?;

            c.register_alias_for_argument(
                &limiter_id,
                RATE_LIMITER_FACTORY_INTERFACE,
                Some(&format!("{name}.limiter")),
                Some(&name),
            )?;
        }

        for (name, limiter_config) in compound_limiters {
            let sub_limiters = array(&limiter_config, "limiters");
            if sub_limiters.is_empty() {
                return Err(Error::logic(format!(
                    "Compound rate limiter \"{name}\" requires at least one sub-limiter."
                )));
            }

            // array_diff($limiterConfig['limiters'], $limiters)
            if sub_limiters
                .values()
                .any(|l| !limiters.contains(&string(l)))
            {
                return Err(Error::logic(format!(
                    "Compound rate limiter \"{name}\" requires at least one sub-limiter to be configured."
                )));
            }

            let limiter_id = format!("limiter.{name}");
            let references: PhpArray = sub_limiters
                .iter()
                .map(|(k, l)| {
                    (
                        k.clone(),
                        Value::from(Reference::new(format!("limiter.{}", string(l)))),
                    )
                })
                .collect();
            c.register(&limiter_id, Some(COMPOUND_RATE_LIMITER_FACTORY))?
                .add_tag("rate_limiter", php_array!["name" => name.as_str()])
                .add_argument(IteratorArgument::new(references));

            c.register_alias_for_argument(
                &limiter_id,
                RATE_LIMITER_FACTORY_INTERFACE,
                Some(&format!("{name}.limiter")),
                Some(&name),
            )?;
        }
        Ok(())
    }
}

/// An array key as PHP's string interpolation writes it.
fn key(key: &Key) -> String {
    match key {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => s.to_string_lossy().into_owned(),
    }
}
