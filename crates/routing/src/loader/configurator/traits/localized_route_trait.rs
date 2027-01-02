//! Port of Symfony\Component\Routing\Loader\Configurator\Traits\LocalizedRouteTrait.php:
//! a route, or one route for each locale, added to a collection.
//!
//! PHP adds the same `Route` objects to the collection it returns and to
//! `$collection`. Here each collection gets its own copy, and the
//! [`Links`] say which name in the returned collection is which name in
//! `$collection`, for a caller that changes the routes afterwards
//! (`RouteConfigurator`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/Configurator/Traits/LocalizedRouteTrait.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_config::Error as ConfigError;

use super::{bytes_of, key_of};
use crate::loader::{cfg, logic};
use crate::route::Route;
use crate::route_collection::RouteCollection;

/// For each route of the returned collection (by its name there), its
/// name in the collection it was also added to.
pub type Links = Vec<(PhpString, PhpString)>;

/// `createRoute($path)`: `new Route($path)` unless the using class
/// overrides it.
pub type CreateRoute<'a> = &'a dyn Fn(&[u8]) -> Result<Route, ConfigError>;

/// `new Route($path)`, the trait's own `createRoute()`.
pub fn new_route(path: &[u8]) -> Result<Route, ConfigError> {
    Route::new(path.to_vec()).map_err(cfg)
}

fn concat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

fn missing_keys(prefixes: &PhpArray, path: &PhpArray) -> Vec<String> {
    prefixes
        .keys()
        .filter(|k| !path.contains_key(k))
        .map(|k| String::from_utf8_lossy(&key_of(k)).into_owned())
        .collect()
}

/// `createLocalizedRoute($collection, $name, $path, $namePrefix,
/// $prefixes)`.
pub fn create_localized_route(
    collection: &mut RouteCollection,
    name: &[u8],
    path: &Value,
    name_prefix: &[u8],
    prefixes: Option<&PhpArray>,
    create_route: CreateRoute<'_>,
) -> Result<(RouteCollection, Links), ConfigError> {
    let shown = String::from_utf8_lossy(name);
    let mut paths: Vec<(Key, Vec<u8>)> = Vec::new();
    let mut routes = RouteCollection::new();
    let mut links = Links::new();

    if let Value::Array(path) = path {
        match prefixes {
            None => paths = path.iter().map(|(k, p)| (k.clone(), bytes_of(p))).collect(),
            Some(prefixes) => {
                let missing = missing_keys(prefixes, path);
                if !missing.is_empty() {
                    return Err(logic(format!(
                        "Route \"{shown}\" is missing routes for locale(s) \"{}\".",
                        missing.join("\", \"")
                    )));
                }
                for (locale, locale_path) in path.iter() {
                    let Some(prefix) = prefixes.get(locale).filter(|p| !p.is_null()) else {
                        return Err(logic(format!(
                            "Route \"{shown}\" with locale \"{}\" is missing a corresponding prefix in its parent collection.",
                            String::from_utf8_lossy(&key_of(locale))
                        )));
                    };
                    paths.push((
                        locale.clone(),
                        concat(&[&bytes_of(prefix), &bytes_of(locale_path)]),
                    ));
                }
            }
        }
    } else if let Some(prefixes) = prefixes {
        let path = bytes_of(path);
        for (locale, prefix) in prefixes.iter() {
            paths.push((locale.clone(), concat(&[&bytes_of(prefix), &path])));
        }
    } else {
        let full = PhpString::from(concat(&[name_prefix, name]));
        let route = create_route(&bytes_of(path))?;
        routes.add(full.clone(), route.clone(), 0);
        collection.add(full.clone(), route, 0);
        links.push((full.clone(), full));
        return Ok((routes, links));
    }

    for (locale, path) in paths {
        if locale == Key::Int(0) {
            let route = create_route(&path)?;
            let local_name = PhpString::from(name);
            let full_name = PhpString::from(concat(&[name_prefix, name]));
            routes.add(local_name.clone(), route.clone(), 0);
            collection.add(full_name.clone(), route, 0);
            links.push((local_name, full_name));

            continue;
        }

        let locale_bytes = key_of(&locale);
        let mut route = create_route(&path)?;
        route
            .set_default(b"_locale", locale.to_value())
            .map_err(cfg)?;
        route
            .set_requirement(
                b"_locale",
                &php2rs_compatibility_tools::regex::preg_quote(&locale_bytes, None),
            )
            .map_err(cfg)?;
        route
            .set_default(
                b"_canonical_route",
                Value::string(concat(&[name_prefix, name])),
            )
            .map_err(cfg)?;
        let local_name = PhpString::from(concat(&[name, b".", &locale_bytes]));
        let full_name = PhpString::from(concat(&[name_prefix, name, b".", &locale_bytes]));
        routes.add(local_name.clone(), route.clone(), 0);
        collection.add(full_name.clone(), route, 0);
        links.push((local_name, full_name));
    }

    Ok((routes, links))
}
