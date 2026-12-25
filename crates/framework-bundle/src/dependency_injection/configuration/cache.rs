//! Port of `Configuration::addCacheSection()`, `addPhpErrorsSection()`
//! and `addExceptionsSection()` (symfony/framework-bundle).
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Configuration.php

use php_value::{Key, PhpArray, Value};
use symfony_config::Error;
use symfony_config::definition::builder::ExprType;

use super::php::{count, get, get_index, isset, offset, push};
use super::{Env, Root};

/// `Psr\Log\LogLevel`'s constants, in declaration order.
const LOG_LEVELS: [&str; 8] = [
    "emergency",
    "alert",
    "critical",
    "error",
    "warning",
    "notice",
    "info",
    "debug",
];

/// A pool's `adapters`: a list of adapter names, keyed by provider where
/// one is given.
fn normalize_adapters(values: Value) -> Result<Value, Error> {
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
            get(v, "name")
                .filter(|n| !n.is_null())
                .cloned()
                .unwrap_or_else(|| v.clone())
        };
        if matches!(k, Key::Int(_)) && matches!(v, Value::String(_)) {
            push(&mut adapters, v.clone())?;
        } else if !matches!(v, Value::Array(_)) {
            adapters.insert(k.clone(), v.clone());
        } else if isset(v, "provider") {
            let provider = get(v, "provider").cloned().unwrap_or_default();
            adapters.insert(offset(&provider)?, name_or_self());
        } else {
            push(&mut adapters, name_or_self())?;
        }
    }
    Ok(Value::Array(adapters))
}

#[expect(clippy::too_many_lines, reason = "one function, as upstream's")]
pub(super) fn add_cache_section(root: &Root, env: &Env) -> Result<(), Error> {
    let pdo_provider = if env.will_be_available("doctrine/dbal", "Doctrine\\DBAL\\Connection")
        && env.class_exists("Symfony\\Component\\Cache\\Adapter\\DoctrineAdapter")
    {
        Value::from("database_connection")
    } else {
        Value::Null
    };
    root.children()
        .array_node("cache", None)?
        .info("Cache configuration")
        .add_defaults_if_not_set()
        .children()
        .scalar_node("prefix_seed")?
        .info("Used to namespace cache keys when using several apps with the same shared backend.")
        .default_value(Value::from("_%kernel.project_dir%.%kernel.container_class%"))?
        .example(Value::from("my-application-name/%kernel.environment%"))?
        .end()
        .scalar_node("app")?
        .info("App related cache pools configuration.")
        .default_value(Value::from("cache.adapter.filesystem"))?
        .end()
        .scalar_node("system")?
        .info("System related cache pools configuration.")
        .default_value(Value::from("cache.adapter.system"))?
        .end()
        .scalar_node("directory")?
        .default_value(Value::from("%kernel.share_dir%/pools/app"))?
        .end()
        .scalar_node("default_psr6_provider")?
        .end()
        .scalar_node("default_redis_provider")?
        .default_value(Value::from("redis://localhost"))?
        .end()
        .scalar_node("default_valkey_provider")?
        .default_value(Value::from("valkey://localhost"))?
        .end()
        .scalar_node("default_memcached_provider")?
        .default_value(Value::from("memcached://localhost"))?
        .end()
        .scalar_node("default_doctrine_dbal_provider")?
        .default_value(Value::from("database_connection"))?
        .end()
        .scalar_node("default_pdo_provider")?
        .default_value(pdo_provider)?
        .end()
        .array_node("pools", Some("pool"))?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .array_prototype()?
        .validate()
        .if_true_with(|v| {
            Ok::<_, Error>(
                isset(v, "provider")
                    && count(get(v, "adapters").unwrap_or(&Value::Null))? > 1,
            )
        })
        .then_invalid("Pool cannot have a \"provider\" while more than one adapter is defined")
        .end()?
        .children()
        .array_node("adapters", Some("adapter"))?
        .normalize_keys(false)
        .perform_no_deep_merging()
        .info("One or more adapters to chain for creating the pool, defaults to \"cache.app\".")
        .accept_and_wrap(&[ExprType::String], None)?
        .before_normalization()
        .if_array()
        .then(normalize_adapters)
        .end()?
        .prototype("scalar")?
        .end()
        .end()
        .scalar_node("tags")?
        .default_null()?
        .end()
        .boolean_node("public")?
        .default_false()?
        .end()
        .scalar_node("default_lifetime")?
        .info("Default lifetime of the pool.")
        .example(Value::from("\"300\" for 5 minutes expressed in seconds, \"PT5M\" for five minutes expressed as ISO 8601 time interval, or \"5 minutes\" as a date expression"))?
        .end()
        .scalar_node("provider")?
        .info("Overwrite the setting from the default provider for this adapter.")
        .end()
        .scalar_node("early_expiration_message_bus")?
        .example(Value::from("\"messenger.default_bus\" to send early expiration events to the default Messenger bus."))?
        .end()
        .scalar_node("clearer")?
        .end()
        .scalar_node("marshaller")?
        .info("The marshaller service to use for this pool.")
        .end()
        .end()
        .end()
        .validate()
        .if_true_with(|v| isset(v, "cache.app") || isset(v, "cache.system"))
        .then_invalid("\"cache.app\" and \"cache.system\" are reserved names")
        .end()?
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

/// `php_errors.log` from XML: a list of `{type, logLevel}` becomes
/// `type => logLevel`.
fn normalize_log(v: Value) -> Result<Value, Error> {
    let Value::Array(entries) = &v else {
        return Ok(v);
    };
    if !get_index(&v, 0)
        .and_then(|first| get(first, "type"))
        .is_some_and(Value::is_truthy)
    {
        return Ok(v);
    }
    // Fix XML normalization
    let mut ret = PhpArray::new();
    for entry in entries.values() {
        let field = |name| get(entry, name).cloned().unwrap_or_default();
        ret.insert(offset(&field("type"))?, field("logLevel"));
    }
    Ok(Value::Array(ret))
}

pub(super) fn add_php_errors_section(root: &Root, env: &Env) -> Result<(), Error> {
    root.children()
        .array_node("php_errors", None)?
        .info("PHP errors handling configuration")
        .add_defaults_if_not_set()
        .children()
        .variable_node("log")?
        .info("Use the application logger instead of the PHP logger for logging PHP errors.")
        .example(Value::from("\"true\" to use the default configuration: log all errors. \"false\" to disable. An integer bit field of E_* constants, or an array mapping E_* constants to log levels."))?
        .treat_null_like(Value::Bool(env.debug))
        .default_true()?
        .before_normalization()
        .if_array()
        .then(normalize_log)
        .end()?
        .validate()
        .if_true_with(|v| !matches!(v, Value::Int(_) | Value::Bool(_) | Value::Array(_)))
        .then_invalid("The \"php_errors.log\" parameter should be either an integer, a boolean, or an array")
        .end()?
        .end()
        .boolean_node("throw")?
        .info("Throw PHP errors as \\ErrorException instances.")
        .default_value(Value::Bool(env.debug))?
        .treat_null_like(Value::Bool(env.debug))
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

pub(super) fn add_exceptions_section(root: &Root) -> Result<(), Error> {
    root.children()
        .array_node("exceptions", Some("exception"))?
        .info("Exception handling configuration")
        .use_attribute_as_key("class", true)
        .array_prototype()?
        .children()
        .scalar_node("log_level")?
        .info("The level of log message. Null to let Symfony decide.")
        .validate()
        .if_true_with(|v| {
            !v.is_null()
                && !LOG_LEVELS
                    .iter()
                    .any(|level| v.identical(&Value::from(*level)))
        })
        .then_invalid(format!(
            "The log level is not valid. Pick one among \"{}\".",
            LOG_LEVELS.join("\", \"")
        ))
        .end()?
        .default_null()?
        .end()
        .scalar_node("status_code")?
        .info("The status code of the response. Null or 0 to let Symfony decide.")
        .before_normalization()
        .if_true_with(|v| matches!(v, Value::Int(0)))
        .then(|_| Ok(Value::Null))
        .end()?
        .validate()
        .if_true_with(|v| {
            !v.is_null()
                && (php_value::ops::less(v, &Value::Int(100))
                    || php_value::ops::less(&Value::Int(599), v))
        })
        .then_invalid("The status code is not valid. Pick a value between 100 and 599.")
        .end()?
        .default_null()?
        .end()
        .scalar_node("log_channel")?
        .info("The channel of log message. Null to let Symfony decide.")
        .default_null()?
        .end()
        .end()
        .end()
        .end()
        .end();
    Ok(())
}
