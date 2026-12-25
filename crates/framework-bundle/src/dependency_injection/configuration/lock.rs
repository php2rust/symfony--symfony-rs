//! Port of `Configuration::addLockSection()`, `addSemaphoreSection()`
//! and `addRateLimiterSection()` (symfony/framework-bundle).
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Configuration.php

use php_value::{Key, PhpArray, Value};
use symfony_config::Error;
use symfony_config::definition::builder::ExprType;

use super::php::{assoc, at, get, isset, key_exists, merge_recursive, offset, text};
use super::{Env, Root, toggle};

/// `if (!isset($v[$plural]) && !isset($v[$singular]))`: the whole array
/// is the list, with `enabled` kept at the top.
fn nest(
    plural: &'static str,
    singular: &'static str,
) -> impl Fn(Value) -> Result<Value, Error> + Send + Sync + 'static {
    move |v| {
        if isset(&v, plural) || isset(&v, singular) {
            return Ok(v);
        }
        let Value::Array(mut items) = v else {
            return Ok(v);
        };
        let mut nested = PhpArray::new();
        if key_exists(&items, "enabled") {
            nested.insert("enabled", at(&items, "enabled"));
            items.remove(&Key::from("enabled"));
        }
        let mut result = assoc([(plural, Value::Array(items))]);
        result.union(&nested);
        Ok(Value::Array(result))
    }
}

/// A list of resources: `name => value` for `{name, value}`, `default`
/// otherwise, merged by `array_merge_recursive()`.
fn normalize_resources(v: Value) -> Result<Value, Error> {
    let Value::Array(list) = &v else {
        return Ok(v);
    };
    if !list.is_list() {
        return Ok(v);
    }
    let mut merged = PhpArray::new();
    for resource in list.values() {
        let entry = if matches!(resource, Value::Array(_)) && isset(resource, "name") {
            let name = get(resource, "name").cloned().unwrap_or_default();
            let value = get(resource, "value").cloned().unwrap_or_default();
            let mut e = PhpArray::new();
            e.insert(offset(&name)?, value);
            e
        } else {
            assoc([("default", resource.clone())])
        };
        merge_recursive(&mut merged, &entry)?;
    }
    Ok(Value::Array(merged))
}

pub(super) fn add_lock_section(root: &Root, env: &Env) -> Result<(), Error> {
    let semaphore = env.class_exists("Symfony\\Component\\Lock\\Store\\SemaphoreStore")
        && env.platform.semaphore_supported;
    let node = root.children().array_node("lock", None)?;
    node.info("Lock configuration")
        .normalize_keys(false)
        .accept_and_wrap(&[ExprType::String], Some(b"resources"))?;
    toggle(
        &node,
        env.enable_if_standalone("symfony/lock", "Symfony\\Component\\Lock\\Lock"),
    )?;
    node.before_normalization()
        .if_array()
        .then(nest("resources", "resource"))
        .end()?
        .add_defaults_if_not_set()
        .validate()
        .if_true_with(|v| {
            get(v, "enabled").is_some_and(Value::is_truthy)
                && !get(v, "resources").is_some_and(Value::is_truthy)
        })
        .then_invalid("At least one resource must be defined.")
        .end()?
        .children()
        .array_node("resources", Some("resource"))?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .default_value(Value::Array(assoc([(
            "default",
            Value::Array(PhpArray::list([Value::from(if semaphore {
                "semaphore"
            } else {
                "flock"
            })])),
        )])))?
        .accept_and_wrap(&[ExprType::String], Some(b"default"))?
        .before_normalization()
        .if_array()
        .then(normalize_resources)
        .end()?
        .array_prototype()?
        .perform_no_deep_merging()
        .accept_and_wrap(&[ExprType::String], None)?
        // acceptAndWrap() doesn't list null as an accepted value on purpose,
        // yet the XML loader can yield some and we should convert them to 'null'
        .before_normalization()
        .if_null()
        .then(|_| Ok(Value::Array(PhpArray::list([Value::from("null")]))))
        .end()?
        .prototype("scalar")?
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

pub(super) fn add_semaphore_section(root: &Root, env: &Env) -> Result<(), Error> {
    let node = root.children().array_node("semaphore", None)?;
    node.info("Semaphore configuration")
        .normalize_keys(false)
        .accept_and_wrap(&[ExprType::String], Some(b"resources"))?;
    toggle(
        &node,
        env.enable_if_standalone(
            "symfony/semaphore",
            "Symfony\\Component\\Semaphore\\Semaphore",
        ),
    )?;
    node.before_normalization()
        .if_array()
        .then(nest("resources", "resource"))
        .end()?
        .add_defaults_if_not_set()
        .children()
        .array_node("resources", Some("resource"))?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .requires_at_least_one_element()
        .accept_and_wrap(&[ExprType::String], Some(b"default"))?
        .before_normalization()
        .if_array()
        .then(normalize_resources)
        .end()?
        .prototype("scalar")?
        .end()
        .end()
        .end();
    Ok(())
}

#[expect(clippy::too_many_lines, reason = "one function, as upstream's")]
pub(super) fn add_rate_limiter_section(root: &Root, env: &Env) -> Result<(), Error> {
    let node = root.children().array_node("rate_limiter", None)?;
    node.info("Rate limiter configuration");
    toggle(
        &node,
        env.enable_if_standalone(
            "symfony/rate-limiter",
            "Symfony\\Component\\RateLimiter\\Policy\\TokenBucketLimiter",
        ),
    )?;
    let months = php_pcre::Pcre::new(br"/\b(months?|years?)\b/i")
        .map_err(|e| Error::new(symfony_config::Class::Error, e.to_string()))?;
    node.normalize_keys(false)
        .before_normalization()
        .if_array()
        .then(nest("limiters", "limiter"))
        .end()?
        .children()
        .array_node("limiters", Some("limiter"))?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .array_prototype()?
        .children()
        .scalar_node("lock_factory")?
        .info("The service ID of the lock factory used by this limiter (or null to disable locking).")
        .default_value(Value::from("auto"))?
        .end()
        .scalar_node("cache_pool")?
        .info("The cache pool to use for storing the current limiter state.")
        .default_value(Value::from("cache.rate_limiter"))?
        .end()
        .scalar_node("storage_service")?
        .info("The service ID of a custom storage implementation, this precedes any configured \"cache_pool\".")
        .default_null()?
        .end()
        .enum_node("policy")?
        .info("The algorithm to be used by this limiter.")
        .is_required()?
        .values(vec![
            Value::from("fixed_window"),
            Value::from("token_bucket"),
            Value::from("sliding_window"),
            Value::from("compound"),
            Value::from("no_limit"),
        ])?
        .end()
        .array_node("limiters", Some("limiter"))?
        .info("The limiter names to use when using the \"compound\" policy.")
        .accept_and_wrap(&[ExprType::String], None)?
        .scalar_prototype()?
        .end()
        .end()
        .integer_node("limit")?
        .info("The maximum allowed hits in a fixed interval or burst.")
        .end()
        .scalar_node("interval")?
        .info("Configures the fixed interval if \"policy\" is set to \"fixed_window\" or \"sliding_window\". The value must be a number followed by \"second\", \"minute\", \"hour\", \"day\", \"week\" or \"month\" (or their plural equivalent).")
        .end()
        .array_node("rate", None)?
        .info("Configures the fill rate if \"policy\" is set to \"token_bucket\".")
        .children()
        .scalar_node("interval")?
        .info("Configures the rate interval. The value must be a number followed by \"second\", \"minute\", \"hour\", \"day\", \"week\" or \"month\" (or their plural equivalent).")
        .end()
        .integer_node("amount")?
        .info("Amount of tokens to add each interval.")
        .default_value(Value::Int(1))?
        .end()
        .end()
        .end()
        .scalar_node("anchor_at")?
        .info("Aligns the \"fixed_window\" policy to a calendar (e.g. \"2024-01-05 00:00:00 UTC\" combined with `interval: 1 month` resets the counter on the 5th of each month). UTC if not specified.")
        .default_null()?
        .end()
        .end()
        .validate()
        .if_true_with(|v| {
            let policy = get(v, "policy").cloned().unwrap_or_default();
            let unlimited = policy.identical(&Value::from("no_limit"))
                || policy.identical(&Value::from("compound"));
            !unlimited && !isset(v, "limit")
        })
        .then_invalid("A limit must be provided when using a policy different than \"compound\" or \"no_limit\".")
        .end()?
        .validate()
        .if_true_with(|v| {
            isset(v, "anchor_at")
                && !get(v, "policy").is_some_and(|p| p.identical(&Value::from("fixed_window")))
        })
        .then_invalid("The \"anchor_at\" option is only supported with the \"fixed_window\" policy.")
        .end()?
        .validate()
        .if_true_with(move |v| {
            if !(isset(v, "anchor_at") && isset(v, "interval")) {
                return Ok(false);
            }
            let interval = text(&get(v, "interval").cloned().unwrap_or_default());
            months
                .is_match(&interval)
                .map(|m| !m)
                .map_err(|e| Error::new(symfony_config::Class::Error, e.to_string()))
        })
        .then_invalid("The \"anchor_at\" option requires an \"interval\" of at least one month.")
        .end()?
        .end()
        .end()
        .end()
        .end();
    Ok(())
}
