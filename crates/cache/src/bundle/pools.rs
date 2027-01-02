//! The pools of `CacheBundle.php`: what `loadExtension()` does with the
//! configuration.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache CacheBundle.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_dependency_injection::bundle_support::config::{
    self, array, get, isset, string, strings,
};
use symfony_dependency_injection::bundle_support::tree;
use symfony_dependency_injection::container_builder::EnvFormat;
use symfony_dependency_injection::{
    Alias, ContainerBuilder, Definition, InvalidBehavior, Parameter, Reference, Result,
};

use crate::dependency_injection::CachePoolPass;

const CHAIN_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ChainAdapter";
const TAG_AWARE_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapter";
const EARLY_EXPIRATION_DISPATCHER: &str =
    "Symfony\\Component\\Cache\\Messenger\\EarlyExpirationDispatcher";
const ABSTRACT_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\AbstractAdapter";
const ADAPTER_INTERFACE: &str = "Symfony\\Component\\Cache\\Adapter\\AdapterInterface";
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

/// `\in_array($value, $nativeTagAwareAdapters, true)`.
fn is_native_tag_aware(adapters: &Value) -> bool {
    let Some(adapters) = adapters.as_array() else {
        return false;
    };
    let adapters = Value::Array(adapters.clone());
    [
        "cache.adapter.redis_tag_aware",
        "cache.adapter.valkey_tag_aware",
        "cache.adapter.pdo_tag_aware",
        "cache.adapter.mongodb_tag_aware",
    ]
    .iter()
    .any(|id| adapters.identical(&Value::Array(PhpArray::list([Value::from(*id)]))))
}

/// The pools of `$config`, in `loadExtension()`.
#[expect(
    clippy::too_many_lines,
    reason = "one upstream method, kept in its order"
)]
pub(super) fn register_pools(c: &mut ContainerBuilder, config: &PhpArray) -> Result<()> {
    let version = Parameter::new("container.build_id");
    c.get_definition("cache.adapter.apcu")?
        .replace_argument(2, version.clone())?;
    c.get_definition("cache.adapter.system")?
        .replace_argument(2, version)?;
    c.get_definition("cache.adapter.filesystem")?
        .replace_argument(2, get(config, "directory").clone())?;

    if isset(config, "prefix_seed") {
        c.set_parameter("cache.prefix.seed", get(config, "prefix_seed").clone())?;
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
        "mongodb",
    ] {
        let name = format!("default_{name}_provider");
        if isset(config, &name) {
            let provider = CachePoolPass::get_service_provider(c, &string(get(config, &name)))?;
            c.set_alias(&format!("cache.{name}"), Alias::new(provider, false))?;
        }
    }
    let mut pools = array(config, "pools");
    let configured_pools: Vec<Key> = pools.keys().cloned().collect();
    for name in ["app", "system"] {
        let provider = if name == "app" {
            get(config, "default_provider").clone()
        } else {
            Value::Null
        };
        let adapters = if provider.is_null() {
            php_array![get(config, name).clone()]
        } else {
            PhpArray::new()
        };
        pools.insert(
            format!("cache.{name}").as_str(),
            Value::Array(php_array![
                // an explicit DSN decides which adapter "cache.app" uses, so none is named here
                "adapters" => adapters,
                "provider" => provider,
                "public" => true,
                "tags" => false,
            ]),
        );
    }

    let app_adapter = adapters_of(&pools, "cache.app")
        .as_array()
        .and_then(|adapters| adapters.get(&Key::Int(0)))
        .filter(|adapter| !adapter.is_null())
        .map(string);
    let app_adapter_has_provider = match &app_adapter {
        Some(adapter) if c.has_definition(adapter) => c
            .get_definition(adapter)?
            .tag("cache.pool")
            .get(&Key::Int(0))
            .and_then(Value::as_array)
            .is_some_and(|tag| isset(tag, "provider")),
        _ => false,
    };
    let app_adapter_is_native_tag_aware = app_adapter
        .as_deref()
        .is_some_and(|adapter| is_native_tag_aware(&Value::Array(strings([adapter]))));

    // `$tagAwareId` keeps its value from one pool to the next.
    for (name, pool) in pools.iter() {
        let mut name = config::key(name);
        let mut pool = pool.as_array().cloned().unwrap_or_default();
        if !isset(&pool, "provider") {
            pool.remove(&Key::from("provider"));
        }
        let adapters = get(&pool, "adapters").clone();
        // no adapter named and a provider given: the DSN decides which adapter to build,
        // unless the provider is a service for the adapter of "cache.app", or that adapter handles tags natively
        let mut is_dsn_pool = !adapters.is_truthy() && isset(&pool, "provider");
        if is_dsn_pool && app_adapter_has_provider {
            let provider = string(get(&pool, "provider"));
            is_dsn_pool = !(app_adapter_is_native_tag_aware
                || provider == CachePoolPass::get_service_provider(c, &provider)?);
        }
        let adapters = if adapters.is_truthy() {
            adapters.as_array().cloned().unwrap_or_default()
        } else {
            strings(["cache.app"])
        };
        let mut adapters_out = adapters.clone();

        let mut is_native_tag_aware = is_native_tag_aware(&Value::Array(adapters.clone()));
        let mut provider: Option<Key> = None;
        let mut adapter = String::new();
        for (key, value) in adapters.iter() {
            provider = Some(key.clone());
            adapter = string(value);
            if is_native_tag_aware_of(&pools, &adapter) {
                is_native_tag_aware = true;
            } else if pool_tags(&pools, &adapter).is_truthy() {
                adapter = format!(".{adapter}.inner");
                adapters_out.insert(key.clone(), Value::from(adapter.as_str()));
            }
        }
        pool.insert("adapters", Value::Array(adapters_out.clone()));

        let definition = if is_dsn_pool {
            let provider = CachePoolPass::get_service_provider(c, &string(get(&pool, "provider")))?;
            let definition = Definition::new(
                Some(ADAPTER_INTERFACE),
                php_array![
                    Reference::new(provider),
                    "",
                    0,
                    Reference::new("cache.default_marshaller")
                ],
            );
            definition
                .set_factory(php_array![ABSTRACT_ADAPTER, "createAdapter"])
                .add_method_call(
                    "setLogger",
                    PhpArray::list([Value::from(Reference::with_behavior(
                        "logger",
                        InvalidBehavior::Ignore,
                    ))]),
                    false,
                )?
                .add_tag("monolog.logger", php_array!["channel" => "cache"]);
            pool.union(&php_array![
                "clearer" => "cache.default_clearer",
                "reset" => "reset",
                "pruneable" => true,
            ]);
            definition
        } else if adapters_out.len() == 1 {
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
        if is_native_tag_aware && name == "cache.app" {
            c.set_alias("cache.app.taggable", name.as_str())?;
            definition.add_tag("cache.taggable", php_array!["pool" => name.as_str()]);
        } else if is_native_tag_aware {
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
                .add_tag(
                    "kernel.reset",
                    php_array!["method" => "reset", "on_shutdown" => "flag"],
                )
                .add_tag("monolog.logger", php_array!["channel" => "cache"]);

            pool.insert("name", Value::from(name.as_str()));
            tag_aware_id.clone_from(&name);
            pool.insert("public", Value::Bool(false));
            name = format!(".{name}.inner");
        } else if name != "cache.app" && name != "cache.system" {
            let id = format!(".{name}.taggable");
            c.register(&id, Some(TAG_AWARE_ADAPTER))?
                .add_argument(Reference::new(name.as_str()))
                .add_tag("cache.taggable", php_array!["pool" => name.as_str()])
                .add_tag(
                    "kernel.reset",
                    php_array!["method" => "reset", "on_shutdown" => "flag"],
                );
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
                dispatch_early_expiration(c, &tag_aware_id, &bus)?;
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

    if !configured_pools.is_empty() {
        // bundles merged after this one can replace these pools with their default ones: CachePoolPass puts them back
        let mut definitions = PhpArray::new();
        for name in configured_pools {
            let definition = c.get_definition(&config::key(&name))?;
            definitions.insert(name, definition.into());
        }
        c.register(".cache.configured_pools", None)?
            .set_abstract(true)
            .add_argument(definitions);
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

/// `\in_array($config['pools'][$adapter]['adapters'] ?? null, $nativeTagAwareAdapters, true)`.
fn is_native_tag_aware_of(pools: &PhpArray, adapter: &str) -> bool {
    is_native_tag_aware(&adapters_of(pools, adapter))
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

/// A pool's `adapters`: a list of adapter names, keyed by provider where
/// one is given.
pub(super) fn normalize_adapters(values: Value) -> std::result::Result<Value, ConfigError> {
    let Value::Array(values) = values else {
        return Ok(values);
    };
    if values.keys().eq([&Key::Int(0)])
        && let Some(first @ Value::Array(_)) = values.get(&Key::Int(0))
    {
        return Ok(first.clone());
    }
    let mut adapters = PhpArray::new();
    for (k, v) in values.iter() {
        let name_or_self = || {
            tree::get(v, "name")
                .filter(|n| !n.is_null())
                .cloned()
                .unwrap_or_else(|| v.clone())
        };
        if matches!(k, Key::Int(_)) && matches!(v, Value::String(_)) {
            tree::push(&mut adapters, v.clone())?;
        } else if !matches!(v, Value::Array(_)) {
            adapters.insert(k.clone(), v.clone());
        } else if tree::isset(v, "provider") {
            let provider = tree::get(v, "provider").cloned().unwrap_or_default();
            adapters.insert(tree::offset(&provider)?, name_or_self());
        } else {
            tree::push(&mut adapters, name_or_self())?;
        }
    }
    Ok(Value::Array(adapters))
}
