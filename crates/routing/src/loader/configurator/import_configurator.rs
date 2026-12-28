//! Port of Symfony\Component\Routing\Loader\Configurator\ImportConfigurator.php.
//!
//! Dropping the configurator is `__destruct()`: the imported routes go
//! to the parent collection. `__serialize()` and `__unserialize()`, which
//! refuse, have no Rust counterpart: the configurator is not
//! serializable.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/Configurator/ImportConfigurator.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_config::Error as ConfigError;

use super::traits::{RouteTrait, add_host, add_prefix};
use crate::exception::Error;
use crate::loader::cfg;
use crate::route::Route;
use crate::route_collection::RouteCollectionObject;

/// `ImportConfigurator`.
#[derive(Debug)]
pub struct ImportConfigurator {
    parent: Arc<RouteCollectionObject>,
    route: Arc<RouteCollectionObject>,
}

impl ImportConfigurator {
    /// `new ImportConfigurator($parent, $route)`.
    pub fn new(parent: Arc<RouteCollectionObject>, route: Arc<RouteCollectionObject>) -> Self {
        Self { parent, route }
    }

    /// `prefix($prefix, $trailingSlashOnRoot)`: the prefix (`string`), or
    /// the prefixes by locale (`array`), of the imported paths.
    ///
    /// # Errors
    ///
    /// A route whose locale has no prefix.
    pub fn prefix(
        &self,
        prefix: impl Into<Value>,
        trailing_slash_on_root: bool,
    ) -> Result<&Self, ConfigError> {
        add_prefix(
            &mut self.route.lock(),
            &prefix.into(),
            trailing_slash_on_root,
        )?;
        Ok(self)
    }

    /// `namePrefix($namePrefix)`: a prefix for the imported route names.
    ///
    /// # Errors
    ///
    /// A `_canonical_route` default that is not a string.
    pub fn name_prefix(&self, name_prefix: &str) -> Result<&Self, ConfigError> {
        self.route
            .lock()
            .add_name_prefix(name_prefix.as_bytes())
            .map_err(cfg)?;
        Ok(self)
    }

    /// `host($host)`: the host (`string`), or the hosts by locale
    /// (`array`), of the imported routes.
    ///
    /// # Errors
    ///
    /// A route whose locale has no host.
    pub fn host(&self, host: impl Into<Value>) -> Result<&Self, ConfigError> {
        add_host(&mut self.route.lock(), &host.into())?;
        Ok(self)
    }
}

impl RouteTrait for ImportConfigurator {
    fn each_route(
        &self,
        f: &mut dyn FnMut(&mut Route) -> Result<(), Error>,
    ) -> Result<(), ConfigError> {
        let mut route = self.route.lock();
        let names: Vec<PhpString> = route.all().into_iter().map(|(n, _)| n.clone()).collect();
        for name in names {
            if let Some(r) = route.get_mut(&name).map_err(cfg)? {
                f(r).map_err(cfg)?;
            }
        }
        Ok(())
    }
}

impl Drop for ImportConfigurator {
    fn drop(&mut self) {
        if Arc::ptr_eq(&self.parent, &self.route) {
            return;
        }
        let routes = self.route.lock().clone();
        self.parent.lock().add_collection(routes);
    }
}
