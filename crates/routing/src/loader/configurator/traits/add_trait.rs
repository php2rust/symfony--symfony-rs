//! Port of Symfony\Component\Routing\Loader\Configurator\Traits\AddTrait.php:
//! `add()` and `alias()`, which start a route or an alias.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/Configurator/Traits/AddTrait.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::Error as ConfigError;

use super::localized_route_trait::{create_localized_route, new_route};
use crate::loader::cfg;
use crate::loader::configurator::collection_configurator::CollectionState;
use crate::loader::configurator::{AliasConfigurator, ErrorSlot, RouteConfigurator};
use crate::route_collection::RouteCollectionObject;

/// The protected properties the trait reads, and what `$this` is.
pub struct AddContext {
    /// `$this->collection`.
    pub(crate) collection: Arc<RouteCollectionObject>,
    /// `$this->name`, the name prefix.
    pub(crate) name: Vec<u8>,
    /// `$this->prefixes`.
    pub(crate) prefixes: Option<PhpArray>,
    /// The `$parentConfigurator` a new `RouteConfigurator` keeps.
    pub(crate) parent_configurator: Option<Arc<CollectionState>>,
    /// The `CollectionConfigurator` whose `createRoute()` is `$this`'s,
    /// if `$this` is one.
    pub(crate) create_from: Option<Arc<CollectionState>>,
    /// Where errors of `__destruct()` go.
    pub(crate) errors: ErrorSlot,
}

/// `AddTrait`.
pub trait AddTrait {
    /// The properties and the class of `$this`.
    fn add_context(&self) -> AddContext;

    /// `add($name, $path)`: adds a route; `path` is a path (`string`) or
    /// the paths by locale (`array`).
    ///
    /// # Errors
    ///
    /// A path Route refuses, or the `LogicException`s of
    /// `createLocalizedRoute()`.
    fn add(&self, name: &str, path: impl Into<Value>) -> Result<RouteConfigurator, ConfigError> {
        let context = self.add_context();
        let path = path.into();
        let create = |p: &[u8]| match &context.create_from {
            Some(state) => state.create_route(p),
            None => new_route(p),
        };
        let (routes, links) = {
            let mut collection = context.collection.lock();
            create_localized_route(
                &mut collection,
                name.as_bytes(),
                &path,
                &context.name,
                context.prefixes.as_ref(),
                &create,
            )?
        };
        Ok(RouteConfigurator::new(
            context.collection,
            routes,
            links,
            context.name,
            context.parent_configurator,
            context.prefixes,
            context.errors,
        ))
    }

    /// `alias($name, $alias)`: adds an alias.
    ///
    /// # Errors
    ///
    /// An alias that names itself.
    fn alias(&self, name: &str, alias: &str) -> Result<AliasConfigurator, ConfigError> {
        let context = self.add_context();
        context
            .collection
            .lock()
            .add_alias(name.as_bytes(), alias.as_bytes())
            .map_err(cfg)?;
        Ok(AliasConfigurator::new(context.collection, name.as_bytes()))
    }

    /// `__invoke($name, $path)`: `add()`.
    ///
    /// # Errors
    ///
    /// As [`AddTrait::add`].
    fn invoke(&self, name: &str, path: impl Into<Value>) -> Result<RouteConfigurator, ConfigError> {
        self.add(name, path)
    }
}
