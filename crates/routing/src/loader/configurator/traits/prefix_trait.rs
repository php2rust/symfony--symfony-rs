//! Port of Symfony\Component\Routing\Loader\Configurator\Traits\PrefixTrait.php:
//! a path prefix, or a prefix for each locale, for the routes of a
//! collection.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/Configurator/Traits/PrefixTrait.php

use std::collections::HashMap;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_config::Error as ConfigError;

use super::{bytes_of, key_of};
use crate::loader::{cfg, invalid_argument};
use crate::php::{trim, trim_char};
use crate::route::Route;
use crate::route_collection::RouteCollection;

/// `trim(trim($prefix), '/')`.
fn trimmed(prefix: &[u8]) -> Vec<u8> {
    trim_char(trim(prefix), b'/', true).to_vec()
}

fn concat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

#[expect(
    clippy::too_many_lines,
    reason = "one function, as upstream's addPrefix()"
)]
/// `addPrefix($routes, $prefix, $trailingSlashOnRoot)`: `prefix` is a
/// prefix (`string`) or the prefixes by locale (`array`).
pub fn add_prefix(
    routes: &mut RouteCollection,
    prefix: &Value,
    trailing_slash_on_root: bool,
) -> Result<(), ConfigError> {
    if let Value::Array(prefix) = prefix {
        let prefixes: Vec<(Key, Vec<u8>)> = prefix
            .iter()
            .map(|(locale, p)| (locale.clone(), trimmed(&bytes_of(p))))
            .collect();
        let mut by_locale = PhpArray::new();
        for (locale, p) in &prefixes {
            by_locale.insert(locale.clone(), Value::string(p.clone()));
        }

        let mut aliases: HashMap<Vec<u8>, Vec<PhpString>> = HashMap::new();
        for (name, alias) in routes.aliases() {
            aliases
                .entry(alias.id().to_vec())
                .or_default()
                .push(name.clone());
        }

        let all: Vec<(PhpString, Route)> = routes
            .all()
            .into_iter()
            .map(|(n, r)| (n.clone(), r.clone()))
            .collect();
        for (name, route) in all {
            let root_path = |path: &PhpString| -> Vec<u8> {
                if !trailing_slash_on_root && path.as_bytes() == b"/" {
                    Vec::new()
                } else {
                    path.to_vec()
                }
            };
            match route.default_value(b"_locale").filter(|l| !l.is_null()) {
                None => {
                    let priority = routes.priority(&name).unwrap_or(0);
                    routes.remove(&name);
                    let route_aliases = aliases.get(name.as_bytes()).cloned().unwrap_or_default();
                    for alias_name in &route_aliases {
                        routes.remove(alias_name);
                    }
                    for (locale, locale_prefix) in &prefixes {
                        let locale_bytes = key_of(locale);
                        let mut localized = route.clone();
                        localized
                            .set_default(b"_locale", locale.to_value())
                            .map_err(cfg)?;
                        localized
                            .set_requirement(
                                b"_locale",
                                &php2rs_compatibility_tools::regex::preg_quote(&locale_bytes, None),
                            )
                            .map_err(cfg)?;
                        localized
                            .set_default(b"_canonical_route", Value::String(name.clone()))
                            .map_err(cfg)?;
                        localized
                            .set_path(concat(&[locale_prefix, &root_path(route.path())]))
                            .map_err(cfg)?;
                        let localized_name = concat(&[&name, b".", &locale_bytes]);
                        routes.add(localized_name.clone(), localized, priority);
                        for alias_name in &route_aliases {
                            routes
                                .add_alias(
                                    &concat(&[alias_name, b".", &locale_bytes]),
                                    &localized_name,
                                )
                                .map_err(cfg)?;
                        }
                    }
                }
                Some(locale) => {
                    let locale = bytes_of(locale);
                    let Some(locale_prefix) = by_locale
                        .get(&Key::from_bytes(&locale))
                        .filter(|p| !p.is_null())
                    else {
                        return Err(invalid_argument(format!(
                            "Route \"{}\" with locale \"{}\" is missing a corresponding prefix in its parent collection.",
                            String::from_utf8_lossy(&name),
                            String::from_utf8_lossy(&locale)
                        )));
                    };
                    let mut route = route.clone();
                    let path = concat(&[&bytes_of(locale_prefix), &root_path(route.path())]);
                    route.set_path(path).map_err(cfg)?;
                    let priority = routes.priority(&name).unwrap_or(0);
                    routes.add(name, route, priority);
                }
            }
        }

        return Ok(());
    }

    let prefix = bytes_of(prefix);
    routes
        .add_prefix(&prefix, &PhpArray::new(), &PhpArray::new())
        .map_err(cfg)?;
    if !trailing_slash_on_root {
        let root_path = Route::new(concat(&[&trimmed(&prefix), b"/"]))
            .map_err(cfg)?
            .path()
            .to_vec();
        let names: Vec<PhpString> = routes.all().into_iter().map(|(n, _)| n.clone()).collect();
        for name in names {
            if let Some(route) = routes.get_mut(&name).map_err(cfg)?
                && route.path().as_bytes() == root_path.as_slice()
            {
                let mut end = root_path.len();
                while end > 0 && root_path[end - 1] == b'/' {
                    end -= 1;
                }
                route.set_path(root_path[..end].to_vec()).map_err(cfg)?;
            }
        }
    }
    Ok(())
}
