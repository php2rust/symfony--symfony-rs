//! Port of Symfony\Component\Routing\Loader\Configurator\Traits\HostTrait.php:
//! a host, or a host for each locale, for the routes of a collection.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/Configurator/Traits/HostTrait.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_config::Error as ConfigError;

use super::{AliasesByTarget, add_localized_aliases, bytes_of, has_localized_path, key_of};
use crate::loader::{cfg, invalid_argument};
use crate::route_collection::RouteCollection;

/// `addHost($routes, $hosts)`: `hosts` is a host (`string`) or the hosts
/// by locale (`array`).
pub fn add_host(routes: &mut RouteCollection, hosts: &Value) -> Result<(), ConfigError> {
    let hosts = match hosts {
        Value::Array(hosts) if !hosts.is_empty() => hosts,
        other => {
            let host = if other.is_truthy() {
                bytes_of(other)
            } else {
                Vec::new()
            };
            return routes
                .set_host(&host, &PhpArray::new(), &PhpArray::new())
                .map_err(cfg);
        }
    };

    let aliases = AliasesByTarget::of(routes);
    let all: Vec<(PhpString, crate::route::Route)> = routes
        .all()
        .into_iter()
        .map(|(n, r)| (n.clone(), r.clone()))
        .collect();
    for (name, route) in all.iter().cloned() {
        match route.default_value(b"_locale").filter(|l| !l.is_null()) {
            None => {
                let priority = routes.priority(&name).unwrap_or(0);
                routes.remove(&name);
                let route_aliases = aliases.of_route(&name);
                for (locale, host) in hosts.iter() {
                    let locale_bytes = key_of(locale);
                    let localized_name = [name.as_bytes(), b".", &locale_bytes].concat();
                    if has_localized_path(&all, &localized_name, &name) {
                        add_localized_aliases(routes, &route_aliases, &locale_bytes)?;
                        continue;
                    }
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
                    localized.set_host(bytes_of(host)).map_err(cfg)?;
                    routes.add(localized_name, localized, priority);
                    add_localized_aliases(routes, &route_aliases, &locale_bytes)?;
                }
            }
            Some(locale) => {
                let locale = bytes_of(locale);
                let Some(host) = hosts
                    .get(&Key::from_bytes(&locale))
                    .filter(|h| !h.is_null())
                else {
                    return Err(invalid_argument(format!(
                        "Route \"{}\" with locale \"{}\" is missing a corresponding host in its parent collection.",
                        String::from_utf8_lossy(&name),
                        String::from_utf8_lossy(&locale)
                    )));
                };
                let mut route = route.clone();
                route.set_host(bytes_of(host)).map_err(cfg)?;
                route
                    .set_requirement(
                        b"_locale",
                        &php2rs_compatibility_tools::regex::preg_quote(&locale, None),
                    )
                    .map_err(cfg)?;
                let priority = routes.priority(&name).unwrap_or(0);
                routes.add(name, route, priority);
            }
        }
    }
    Ok(())
}
