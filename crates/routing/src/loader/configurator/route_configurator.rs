//! Port of Symfony\Component\Routing\Loader\Configurator\RouteConfigurator.php.
//!
//! PHP's `$this->route` holds the same `Route` objects as the collection
//! the routes were added to. Here the configurator keeps its own copy
//! and, after each change, writes every route back to the collection
//! under the name it has there ([`Links`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/Configurator/RouteConfigurator.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_config::Error as ConfigError;

use super::ErrorSlot;
use super::collection_configurator::CollectionState;
use super::traits::add_trait::AddContext;
use super::traits::{AddTrait, Links, RouteTrait, add_host};
use crate::exception::Error;
use crate::loader::cfg;
use crate::route::Route;
use crate::route_collection::{RouteCollection, RouteCollectionObject};

/// `RouteConfigurator`.
#[derive(Debug)]
pub struct RouteConfigurator {
    collection: Arc<RouteCollectionObject>,
    route: Mutex<RouteCollection>,
    links: Mutex<Links>,
    name: Vec<u8>,
    /// Kept for its `__destruct()` to come after this configurator's
    /// last use ("for GC control").
    parent_configurator: Option<Arc<CollectionState>>,
    prefixes: Option<PhpArray>,
    errors: ErrorSlot,
}

impl RouteConfigurator {
    /// `new RouteConfigurator($collection, $route, $name,
    /// $parentConfigurator, $prefixes)`, with the links of `route`'s
    /// names to `collection`'s.
    pub(crate) fn new(
        collection: Arc<RouteCollectionObject>,
        route: RouteCollection,
        links: Links,
        name: Vec<u8>,
        parent_configurator: Option<Arc<CollectionState>>,
        prefixes: Option<PhpArray>,
        errors: ErrorSlot,
    ) -> Self {
        Self {
            collection,
            route: Mutex::new(route),
            links: Mutex::new(links),
            name,
            parent_configurator,
            prefixes,
            errors,
        }
    }

    fn route(&self) -> MutexGuard<'_, RouteCollection> {
        self.route.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn links(&self) -> MutexGuard<'_, Links> {
        self.links.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The routes this configurator sets (`$this->route`).
    pub fn routes(&self) -> RouteCollection {
        self.route().clone()
    }

    /// Writes the routes back to the collection.
    fn sync(&self, route: &RouteCollection) -> Result<(), ConfigError> {
        let links = self.links().clone();
        let mut collection = self.collection.lock();
        for (local, full) in links {
            let Some(changed) = route.get(&local).map_err(cfg)? else {
                continue;
            };
            if let Some(target) = collection.get_mut(&full).map_err(cfg)? {
                *target = changed.clone();
            }
        }
        Ok(())
    }

    /// `host($host)`: the host (`string`), or the hosts by locale
    /// (`array`).
    ///
    /// # Errors
    ///
    /// A route whose locale has no host.
    pub fn host(&self, host: impl Into<Value>) -> Result<&Self, ConfigError> {
        let host = host.into();
        let mut route = self.route();
        let previous_routes = route.clone();
        add_host(&mut route, &host)?;
        {
            let mut collection = self.collection.lock();
            for (name, _) in previous_routes.all() {
                if route.get(name).map_err(cfg)?.is_none() {
                    collection.remove(name);
                }
            }
            collection.add_collection(route.clone());
        }
        {
            let names: Vec<PhpString> = route.all().into_iter().map(|(n, _)| n.clone()).collect();
            let mut links = self.links();
            links.retain(|(local, _)| names.contains(local));
            for name in names {
                if !links.iter().any(|(l, f)| *l == name && *f == name) {
                    links.push((name.clone(), name));
                }
            }
        }
        self.sync(&route)?;
        Ok(self)
    }
}

impl RouteTrait for RouteConfigurator {
    fn each_route(
        &self,
        f: &mut dyn FnMut(&mut Route) -> Result<(), Error>,
    ) -> Result<(), ConfigError> {
        let mut route = self.route();
        let names: Vec<PhpString> = route.all().into_iter().map(|(n, _)| n.clone()).collect();
        for name in names {
            if let Some(r) = route.get_mut(&name).map_err(cfg)? {
                f(r).map_err(cfg)?;
            }
        }
        self.sync(&route)
    }
}

impl AddTrait for RouteConfigurator {
    fn add_context(&self) -> AddContext {
        AddContext {
            collection: Arc::clone(&self.collection),
            name: self.name.clone(),
            prefixes: self.prefixes.clone(),
            parent_configurator: self.parent_configurator.clone(),
            create_from: None,
            errors: self.errors.clone(),
        }
    }
}
