//! `Symfony\Component\Routing\Loader\Configurator\Traits`: the code the
//! configurators and the file loaders share, as functions on a
//! collection.
//!
//! Upstream: none

use std::collections::HashMap;

pub mod add_trait;
pub mod glob_resource_trait;
pub mod host_trait;
pub mod localized_route_trait;
pub mod prefix_trait;
pub mod route_trait;

pub use add_trait::AddTrait;
pub use glob_resource_trait::track_glob_resource;
pub use host_trait::add_host;
pub use localized_route_trait::{Links, create_localized_route};
use php2rs_compatibility_tools::value::{Key, PhpString, Value};
pub use prefix_trait::add_prefix;
pub use route_trait::RouteTrait;
use symfony_config::Error as ConfigError;

use crate::alias::Alias;
use crate::loader::cfg;
use crate::route::Route;
use crate::route_collection::RouteCollection;

/// `(string) $value`; arrays and objects that cannot be strings give `''`.
pub(crate) fn bytes_of(value: &Value) -> Vec<u8> {
    value
        .to_php_string_or_stringable()
        .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
}

/// `$key` of a `foreach ($array as $key => ...)`, as a string.
pub(crate) fn key_of(key: &Key) -> Vec<u8> {
    crate::php::key_bytes(key)
}

/// The aliases of a collection by the name each one points to.
struct AliasesByTarget(HashMap<PhpString, Vec<(PhpString, Alias)>>);

impl AliasesByTarget {
    fn of(routes: &RouteCollection) -> Self {
        let mut aliases: HashMap<_, Vec<_>> = HashMap::new();
        for (name, alias) in routes.aliases() {
            aliases
                .entry(alias.id().clone())
                .or_default()
                .push((name.clone(), alias.clone()));
        }
        Self(aliases)
    }

    /// The aliases of the route, and the aliases of these aliases.
    fn of_route(&self, name: &PhpString) -> Vec<(PhpString, Alias)> {
        let mut found = Vec::new();
        let mut names = vec![name];
        while let Some(name) = names.pop() {
            for (alias_name, alias) in self.0.get(name).into_iter().flatten() {
                found.push((alias_name.clone(), alias.clone()));
                names.push(alias_name);
            }
        }
        found
    }
}

/// Adds the aliases of a route again, for its route of one locale.
fn add_localized_aliases(
    routes: &mut RouteCollection,
    aliases: &[(PhpString, Alias)],
    locale: &[u8],
) -> Result<(), ConfigError> {
    for (name, alias) in aliases {
        let localized = routes
            .add_alias(
                &[name.as_bytes(), b".", locale].concat(),
                &[alias.id().as_bytes(), b".", locale].concat(),
            )
            .map_err(cfg)?;

        if let Some(deprecation) = alias.deprecation(b"%alias_id%") {
            localized
                .set_deprecated(
                    deprecation.package,
                    deprecation.version,
                    deprecation.message,
                )
                .map_err(cfg)?;
        }
    }
    Ok(())
}

/// Whether the collection has a route for the localized path of `name`: it
/// has precedence over the path without a locale.
fn has_localized_path(all: &[(PhpString, Route)], localized_name: &[u8], name: &PhpString) -> bool {
    all.iter()
        .find(|(other, _)| other.as_bytes() == localized_name)
        .and_then(|(_, route)| route.default_value(b"_canonical_route"))
        .is_some_and(|canonical| matches!(canonical, Value::String(c) if c == name))
}
