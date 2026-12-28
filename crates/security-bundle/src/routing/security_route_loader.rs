//! Port of Symfony\Bundle\SecurityBundle\Routing\SecurityRouteLoader.php:
//! loads the
//! routes that the firewalls declare, such as their logout paths.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Routing/SecurityRouteLoader.php

use std::sync::Arc;

use symfony_routing::exception::Error;
use symfony_routing::route_collection::RouteCollection;

/// `SecurityRouteLoader::class`.
pub const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Routing\\SecurityRouteLoader";

/// One of the loaders (`callable(): RouteCollection`).
pub type Loader = Arc<dyn Fn() -> Result<RouteCollection, Error> + Send + Sync>;

/// `final class SecurityRouteLoader`.
#[derive(Clone)]
pub struct SecurityRouteLoader {
    loaders: Vec<Loader>,
}

impl SecurityRouteLoader {
    /// `new SecurityRouteLoader($loaders)`.
    pub fn new(loaders: Vec<Loader>) -> Self {
        Self { loaders }
    }

    /// `__invoke()`.
    ///
    /// # Errors
    ///
    /// What a loader throws.
    pub fn invoke(&self) -> Result<RouteCollection, Error> {
        let mut collection = RouteCollection::new();
        for loader in &self.loaders {
            collection.add_collection(loader()?);
        }

        Ok(collection)
    }
}
