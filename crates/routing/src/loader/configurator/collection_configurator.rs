//! Port of Symfony\Component\Routing\Loader\Configurator\CollectionConfigurator.php.
//!
//! The configurator is a handle on its state ([`CollectionState`]);
//! dropping the state, when the configurator and the route configurators
//! and sub-collections it started are all gone, is `__destruct()`: the
//! prefix and the host go to the routes, which go to the parent
//! collection.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/Configurator/CollectionConfigurator.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::Error as ConfigError;

use super::ErrorSlot;
use super::traits::add_trait::AddContext;
use super::traits::{AddTrait, RouteTrait, add_host, add_prefix, bytes_of, key_of};
use crate::exception::Error;
use crate::loader::{cfg, logic};
use crate::route::Route;
use crate::route_collection::{RouteCollection, RouteCollectionObject};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The properties of a `CollectionConfigurator`.
pub struct CollectionState {
    parent: Arc<RouteCollectionObject>,
    name: Vec<u8>,
    collection: Arc<RouteCollectionObject>,
    route: Mutex<Route>,
    prefixes: Mutex<Option<PhpArray>>,
    host: Mutex<Option<Value>>,
    trailing_slash_on_root: AtomicBool,
    /// Kept for its `__destruct()` to come after this one ("for GC
    /// control").
    #[expect(
        dead_code,
        reason = "held only for the order of the drops, as upstream holds it"
    )]
    parent_configurator: Option<Arc<Self>>,
    parent_prefixes: Option<PhpArray>,
    errors: ErrorSlot,
}

impl std::fmt::Debug for CollectionState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CollectionConfigurator")
            .field("name", &String::from_utf8_lossy(&self.name))
            .finish_non_exhaustive()
    }
}

impl CollectionState {
    /// `createRoute($path)`: a copy of the collection's route, with that
    /// path.
    pub(crate) fn create_route(&self, path: &[u8]) -> Result<Route, ConfigError> {
        let mut path = path.to_vec();
        if !self.trailing_slash_on_root.load(Ordering::Relaxed)
            && let Some(prefixes) = lock(&self.prefixes).as_ref()
        {
            for prefix in prefixes.values() {
                let prefix = bytes_of(prefix);
                let mut with_slash = prefix.clone();
                with_slash.push(b'/');
                if path == with_slash {
                    path = prefix;
                    break;
                }
            }
        }

        let mut route = lock(&self.route).clone();
        route.set_path(path).map_err(cfg)?;
        Ok(route)
    }

    fn destruct(&self) -> Result<(), ConfigError> {
        let mut collection = self.collection.lock();
        if lock(&self.prefixes).is_none() {
            let path = Value::String(lock(&self.route).path().clone());
            add_prefix(
                &mut collection,
                &path,
                self.trailing_slash_on_root.load(Ordering::Relaxed),
            )?;
        }
        if let Some(host) = lock(&self.host).as_ref() {
            add_host(&mut collection, host)?;
        }
        let routes: RouteCollection = collection.clone();
        drop(collection);
        if !Arc::ptr_eq(&self.parent, &self.collection) {
            self.parent.lock().add_collection(routes);
        }
        Ok(())
    }
}

impl Drop for CollectionState {
    fn drop(&mut self) {
        if let Err(error) = self.destruct() {
            self.errors.keep(error);
        }
    }
}

/// `CollectionConfigurator`.
#[derive(Debug, Clone)]
pub struct CollectionConfigurator(Arc<CollectionState>);

impl CollectionConfigurator {
    /// `new CollectionConfigurator($parent, $name, $parentConfigurator,
    /// $parentPrefixes)`.
    pub(crate) fn new(
        parent: Arc<RouteCollectionObject>,
        name: Vec<u8>,
        parent_configurator: Option<Arc<CollectionState>>,
        parent_prefixes: Option<PhpArray>,
        errors: ErrorSlot,
    ) -> Result<Self, ConfigError> {
        Ok(Self(Arc::new(CollectionState {
            parent,
            name,
            collection: RouteCollectionObject::new(RouteCollection::new()),
            route: Mutex::new(Route::new("").map_err(cfg)?),
            prefixes: Mutex::new(None),
            host: Mutex::new(None),
            trailing_slash_on_root: AtomicBool::new(true),
            parent_configurator,
            parent_prefixes,
            errors,
        })))
    }

    /// `collection($name)`: creates a sub-collection.
    ///
    /// # Errors
    ///
    /// None in practice.
    pub fn collection(&self, name: &str) -> Result<Self, ConfigError> {
        let mut full = self.0.name.clone();
        full.extend_from_slice(name.as_bytes());
        Self::new(
            Arc::clone(&self.0.collection),
            full,
            Some(Arc::clone(&self.0)),
            lock(&self.0.prefixes).clone(),
            self.0.errors.clone(),
        )
    }

    /// `prefix($prefix, $trailingSlashOnRoot)`: the prefix (`string`), or
    /// the prefixes by locale (`array`), of the collection's paths.
    ///
    /// # Errors
    ///
    /// Locales that do not match the parent collection's prefixes.
    pub fn prefix(
        &self,
        prefix: impl Into<Value>,
        trailing_slash_on_root: bool,
    ) -> Result<&Self, ConfigError> {
        let state = &self.0;
        state
            .trailing_slash_on_root
            .store(trailing_slash_on_root, Ordering::Relaxed);

        match prefix.into() {
            Value::Array(mut prefix) => {
                if let Some(parent_prefixes) = &state.parent_prefixes {
                    let missing: Vec<String> = parent_prefixes
                        .keys()
                        .filter(|k| !prefix.contains_key(k))
                        .map(|k| String::from_utf8_lossy(&key_of(k)).into_owned())
                        .collect();
                    let name = String::from_utf8_lossy(&state.name);
                    if !missing.is_empty() {
                        return Err(logic(format!(
                            "Collection \"{name}\" is missing prefixes for locale(s) \"{}\".",
                            missing.join("\", \"")
                        )));
                    }
                    let locales: Vec<_> =
                        prefix.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                    for (locale, locale_prefix) in locales {
                        let Some(parent) = parent_prefixes.get(&locale).filter(|p| !p.is_null())
                        else {
                            return Err(logic(format!(
                                "Collection \"{name}\" with locale \"{}\" is missing a corresponding prefix in its parent collection.",
                                String::from_utf8_lossy(&key_of(&locale))
                            )));
                        };
                        let mut joined = bytes_of(parent);
                        joined.extend_from_slice(&bytes_of(&locale_prefix));
                        prefix.insert(locale, Value::string(joined));
                    }
                }
                *lock(&state.prefixes) = Some(prefix);
                lock(&state.route).set_path("/").map_err(cfg)?;
            }
            other => {
                *lock(&state.prefixes) = None;
                lock(&state.route).set_path(bytes_of(&other)).map_err(cfg)?;
            }
        }

        Ok(self)
    }

    /// `host($host)`: the host (`string`), or the hosts by locale
    /// (`array`), of the collection's routes.
    pub fn host(&self, host: impl Into<Value>) -> &Self {
        *lock(&self.0.host) = Some(host.into());
        self
    }
}

impl RouteTrait for CollectionConfigurator {
    fn each_route(
        &self,
        f: &mut dyn FnMut(&mut Route) -> Result<(), Error>,
    ) -> Result<(), ConfigError> {
        f(&mut lock(&self.0.route)).map_err(cfg)
    }
}

impl AddTrait for CollectionConfigurator {
    fn add_context(&self) -> AddContext {
        AddContext {
            collection: Arc::clone(&self.0.collection),
            name: self.0.name.clone(),
            prefixes: lock(&self.0.prefixes).clone(),
            parent_configurator: Some(Arc::clone(&self.0)),
            create_from: Some(Arc::clone(&self.0)),
            errors: self.0.errors.clone(),
        }
    }
}
