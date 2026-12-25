//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension.php:
//! `registerCacheConfiguration()`.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/FrameworkExtension.php

use php_value::{Key, PhpArray, Value, php_array};
use symfony_cache::dependency_injection::CachePoolPass;
use symfony_dependency_injection::container_builder::EnvFormat;
use symfony_dependency_injection::{
    Alias, ContainerBuilder, Definition, InvalidBehavior, Parameter, Reference, Result,
};

use super::Ctx;
use super::http::key_string;
use super::php::{array, get, isset, string, strings};

const CHAIN_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ChainAdapter";
const TAG_AWARE_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapter";
const EARLY_EXPIRATION_DISPATCHER: &str =
    "Symfony\\Component\\Cache\\Messenger\\EarlyExpirationDispatcher";
const ARRAY_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ArrayAdapter";
const ADAPTER_INTERFACE: &str = "Symfony\\Component\\Cache\\Adapter\\AdapterInterface";
const PROPERTY_ACCESSOR: &str = "Symfony\\Component\\PropertyAccess\\PropertyAccessor";
const TAG_AWARE_CACHE_INTERFACE: &str = "Symfony\\Contracts\\Cache\\TagAwareCacheInterface";
const CACHE_INTERFACE: &str = "Symfony\\Contracts\\Cache\\CacheInterface";
const CACHE_ITEM_POOL_INTERFACE: &str = "Psr\\Cache\\CacheItemPoolInterface";
const NAMESPACED_POOL_INTERFACE: &str = "Symfony\\Contracts\\Cache\\NamespacedPoolInterface";

/// `$pool['adapters']`'s value as an id.
fn adapters_of(pools: &PhpArray, adapter: &str) -> Value {
    pools
        .get(&Key::from(adapter))
        .and_then(Value::as_array)
        .map_or(Value::Null, |p| get(p, "adapters").clone())
}

/// `\in_array($value, [['cache.adapter.redis_tag_aware'], ['cache.adapter.valkey_tag_aware']], true)`.
fn is_redis_tag_aware(adapters: &Value) -> bool {
    let Some(adapters) = adapters.as_array() else {
        return false;
    };
    let adapters = Value::Array(adapters.clone());
    [
        "cache.adapter.redis_tag_aware",
        "cache.adapter.valkey_tag_aware",
    ]
    .iter()
    .any(|id| adapters.identical(&Value::Array(PhpArray::list([Value::from(*id)]))))
}

/// `registerCacheConfiguration($config, $container)`.
#[expect(
    clippy::too_many_lines,
    reason = "one upstream method, kept in its order"
)]
pub(super) fn register_cache_configuration(config: &PhpArray, ctx: &Ctx) -> Result<()> {
    let mut config = config.clone();
    let mut c = ctx.c();
    let version = Parameter::new("container.build_id");
    c.get_definition("cache.adapter.apcu")?
        .replace_argument(2, version.clone())?;
    c.get_definition("cache.adapter.system")?
        .replace_argument(2, version.clone())?;
    c.get_definition("cache.adapter.filesystem")?
        .replace_argument(2, get(&config, "directory").clone())?;

    if isset(&config, "prefix_seed") {
        c.set_parameter("cache.prefix.seed", get(&config, "prefix_seed").clone())?;
    }
    if c.has_parameter("cache.prefix.seed") {
        // Inline any env vars referenced in the parameter
        let seed = c.get_parameter("cache.prefix.seed")?;
        let seed = c.resolve_env_placeholders(seed, &EnvFormat::Resolve, None)?;
        c.set_parameter("cache.prefix.seed", seed)?;
    }
    for name in [
        "psr6",
        "redis",
        "valkey",
        "memcached",
        "doctrine_dbal",
        "pdo",
    ] {
        let name = format!("default_{name}_provider");
        if isset(&config, &name) {
            let provider =
                CachePoolPass::get_service_provider(&mut c, &string(get(&config, &name)))?;
            c.set_alias(&format!("cache.{name}"), Alias::new(provider, false))?;
        }
    }
    let mut pools = array(&config, "pools");
    for name in ["app", "system"] {
        pools.insert(
            format!("cache.{name}").as_str(),
            Value::Array(php_array![
                "adapters" => Value::Array(PhpArray::list([get(&config, name).clone()])),
                "public" => true,
                "tags" => false,
            ]),
        );
    }
    config.insert("pools", Value::Array(pools.clone()));

    // `$tagAwareId` keeps its value from one pool to the next.
    for (name, pool) in pools.iter() {
        let mut name = key_string(name);
        let mut pool = pool.as_array().cloned().unwrap_or_default();
        let adapters = get(&pool, "adapters").clone();
        let adapters = if adapters.is_truthy() {
            adapters.as_array().cloned().unwrap_or_default()
        } else {
            strings(["cache.app"])
        };
        let mut adapters_out = adapters.clone();

        let mut is_redis_tag_aware = is_redis_tag_aware(&Value::Array(adapters.clone()));
        let mut provider: Option<Key> = None;
        let mut adapter = String::new();
        for (key, value) in adapters.iter() {
            provider = Some(key.clone());
            adapter = string(value);
            if is_redis_tag_aware_of(&pools, &adapter) {
                is_redis_tag_aware = true;
            } else if pool_tags(&pools, &adapter).is_truthy() {
                adapter = format!(".{adapter}.inner");
                adapters_out.insert(key.clone(), Value::from(adapter.as_str()));
            }
        }
        pool.insert("adapters", Value::Array(adapters_out.clone()));

        let definition = if adapters_out.len() == 1 {
            if let Some(Key::Str(provider)) = &provider
                && !isset(&pool, "provider")
            {
                pool.insert("provider", Value::String(provider.clone()));
            }
            Definition::child(&adapter)
        } else {
            pool.insert("reset", Value::from("reset"));
            Definition::new(
                Some(CHAIN_ADAPTER),
                PhpArray::list([Value::Array(adapters_out.clone()), Value::Int(0)]),
            )
        };

        let tags = get(&pool, "tags").clone();
        let mut tag_aware_id = name.clone();
        if is_redis_tag_aware && name == "cache.app" {
            c.set_alias("cache.app.taggable", name.as_str())?;
            definition.add_tag("cache.taggable", php_array!["pool" => name.as_str()]);
        } else if is_redis_tag_aware {
            c.set_alias(&format!(".{name}.inner"), name.as_str())?;
            definition.add_tag("cache.taggable", php_array!["pool" => name.as_str()]);
        } else if tags.is_truthy() {
            let mut tags = tags;
            if !matches!(tags, Value::Bool(true)) && pool_tags(&pools, &string(&tags)).is_truthy() {
                tags = Value::from(format!(".{}.inner", string(&tags)));
            }
            pool.insert("tags", tags.clone());
            c.register(&name, Some(TAG_AWARE_ADAPTER))?
                .add_argument(Reference::new(format!(".{name}.inner")))
                .add_argument(if matches!(tags, Value::Bool(true)) {
                    Value::Null
                } else {
                    Value::from(Reference::new(string(&tags)))
                })
                .add_method_call(
                    "setLogger",
                    PhpArray::list([Value::from(Reference::with_behavior(
                        "logger",
                        InvalidBehavior::Ignore,
                    ))]),
                    false,
                )?
                .set_public(get(&pool, "public").is_truthy())
                .add_tag("cache.taggable", php_array!["pool" => name.as_str()])
                .add_tag("monolog.logger", php_array!["channel" => "cache"]);

            pool.insert("name", Value::from(name.as_str()));
            tag_aware_id.clone_from(&name);
            pool.insert("public", Value::Bool(false));
            name = format!(".{name}.inner");
        } else if name != "cache.app" && name != "cache.system" {
            let id = format!(".{name}.taggable");
            c.register(&id, Some(TAG_AWARE_ADAPTER))?
                .add_argument(Reference::new(name.as_str()))
                .add_tag("cache.taggable", php_array!["pool" => name.as_str()]);
            tag_aware_id = id;
        }

        if name != "cache.app" && name != "cache.system" {
            let pool_name = if isset(&pool, "name") {
                string(get(&pool, "name"))
            } else {
                name.clone()
            };
            if tag_aware_id != name && isset(&pool, "early_expiration_message_bus") {
                let bus = string(get(&pool, "early_expiration_message_bus"));
                dispatch_early_expiration(&c, &tag_aware_id, &bus)?;
            }

            c.register_alias_for_argument(
                &tag_aware_id,
                TAG_AWARE_CACHE_INTERFACE,
                Some(&pool_name),
                None,
            )?;
            c.register_alias_for_argument(&name, CACHE_INTERFACE, Some(&pool_name), None)?;
            c.register_alias_for_argument(
                &name,
                CACHE_ITEM_POOL_INTERFACE,
                Some(&pool_name),
                None,
            )?;
            c.register_alias_for_argument(
                &name,
                NAMESPACED_POOL_INTERFACE,
                Some(&pool_name),
                None,
            )?;
        }

        definition.set_public(get(&pool, "public").is_truthy());
        for key in ["adapters", "public", "tags"] {
            pool.remove(&Key::from(key));
        }

        definition.add_tag("cache.pool", pool);
        c.set_definition(&name, definition)?;
    }

    if ctx.classes.class_exists(PROPERTY_ACCESSOR) {
        let property_access_definition =
            c.register("cache.property_access", Some(ADAPTER_INTERFACE))?;

        if c.get_parameter("kernel.debug")?.is_truthy() {
            property_access_definition.set_class(Some(ARRAY_ADAPTER));
            property_access_definition.set_arguments(php_array![0, false]);
        } else {
            property_access_definition.set_factory(php_array![PROPERTY_ACCESSOR, "createCache"]);
            property_access_definition.set_arguments(PhpArray::list([
                Value::from(""),
                Value::Int(0),
                Value::from(version),
                Value::from(Reference::with_behavior("logger", InvalidBehavior::Ignore)),
            ]));
            property_access_definition.add_tag(
                "cache.pool",
                php_array!["clearer" => "cache.system_clearer"],
            );
            property_access_definition.add_tag("monolog.logger", php_array!["channel" => "cache"]);
        }
    }
    Ok(())
}

/// A tag-aware pool computes the values that expire early on the message
/// bus, as its inner pool does.
fn dispatch_early_expiration(c: &ContainerBuilder, id: &str, bus: &str) -> Result<()> {
    let callback_wrapper = Definition::new(Some("callable"), PhpArray::new());
    callback_wrapper
        .set_factory(php_array![Reference::new(id), "setCallbackWrapper"])
        .add_argument(Value::Null);
    let dispatcher = Definition::new(Some(EARLY_EXPIRATION_DISPATCHER), PhpArray::new());
    dispatcher
        .add_argument(Reference::new(bus))
        .add_argument(Reference::new("reverse_container"))
        .add_argument(callback_wrapper);
    c.get_definition(id)?
        .add_tag("container.reversible", PhpArray::new())
        .add_method_call("setCallbackWrapper", php_array![dispatcher], false)?;
    Ok(())
}

/// `\in_array($config['pools'][$adapter]['adapters'] ?? null, $redisTagAwareAdapters, true)`.
fn is_redis_tag_aware_of(pools: &PhpArray, adapter: &str) -> bool {
    is_redis_tag_aware(&adapters_of(pools, adapter))
}

/// `$config['pools'][$adapter]['tags'] ?? false`.
fn pool_tags(pools: &PhpArray, adapter: &str) -> Value {
    pools
        .get(&Key::from(adapter))
        .and_then(Value::as_array)
        .map_or(Value::Bool(false), |p| {
            let tags = get(p, "tags");
            if tags.is_null() {
                Value::Bool(false)
            } else {
                tags.clone()
            }
        })
}
