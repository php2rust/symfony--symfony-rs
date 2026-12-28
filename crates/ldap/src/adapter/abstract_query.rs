//! Port of Symfony\Component\Ldap\Adapter\AbstractQuery.php: the query
//! options every adapter resolves.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Adapter/AbstractQuery.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_options_resolver::{AllowedValue, DefaultValue, OptionClosure, OptionsResolver};

use super::query_interface::{
    DEREF_ALWAYS, DEREF_FINDING, DEREF_NEVER, DEREF_SEARCHING, SCOPE_BASE, SCOPE_ONE, SCOPE_SUB,
};
use crate::exception::Error;

/// The resolved options of a query.
#[derive(Debug, Clone, PartialEq)]
pub struct QueryOptions {
    /// `filter`: the attributes to read (a string becomes a list).
    pub filter: Vec<PhpString>,
    /// `maxItems`.
    pub max_items: i64,
    /// `timeout`.
    pub timeout: i64,
    /// `deref`.
    pub deref: i64,
    /// `attrsOnly`.
    pub attrs_only: i64,
    /// `scope`.
    pub scope: String,
    /// `pageSize`.
    pub page_size: i64,
    /// All the options as `$this->options` holds them.
    pub resolved: PhpArray,
}

/// `$this->options` of `AbstractQuery::__construct()`.
///
/// # Errors
///
/// What the resolver throws for options that are not defined or not
/// allowed.
pub fn resolve_options(options: &PhpArray) -> Result<QueryOptions, Error> {
    let resolver = OptionsResolver::new();
    resolver.set_defaults([
        ("filter", DefaultValue::from("*")),
        ("maxItems", DefaultValue::from(0)),
        ("timeout", DefaultValue::from(0)),
        ("deref", DefaultValue::from(DEREF_NEVER)),
        ("attrsOnly", DefaultValue::from(0)),
        ("scope", DefaultValue::from(SCOPE_SUB)),
        ("pageSize", DefaultValue::from(0)),
    ])?;
    resolver.set_allowed_values(
        "deref",
        vec![
            AllowedValue::from(DEREF_ALWAYS),
            AllowedValue::from(DEREF_NEVER),
            AllowedValue::from(DEREF_FINDING),
            AllowedValue::from(DEREF_SEARCHING),
        ],
    )?;
    resolver.set_allowed_values(
        "scope",
        vec![
            AllowedValue::from(SCOPE_BASE),
            AllowedValue::from(SCOPE_ONE),
            AllowedValue::from(SCOPE_SUB),
        ],
    )?;
    resolver.set_normalizer(
        "filter",
        OptionClosure::new(|_, value| {
            Ok(match value {
                Value::Array(_) => value,
                other => Value::Array(PhpArray::list([other])),
            })
        }),
    )?;
    let values = resolver.resolve(options)?;
    let get = |name: &str| values.get(&name.into()).cloned().unwrap_or_default();
    let int = |name: &str| php2rs_compatibility_tools::value::ops::to_int(&get(name));
    let filter = match get("filter") {
        Value::Array(list) => list
            .values()
            .map(|v| v.to_php_string().unwrap_or_default())
            .collect(),
        _ => Vec::new(),
    };
    let scope = get("scope")
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned());
    Ok(QueryOptions {
        filter,
        max_items: int("maxItems"),
        timeout: int("timeout"),
        deref: int("deref"),
        attrs_only: int("attrsOnly"),
        scope,
        page_size: int("pageSize"),
        resolved: values,
    })
}
