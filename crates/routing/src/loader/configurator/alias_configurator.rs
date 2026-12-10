//! Port of Symfony\Component\Routing\Loader\Configurator\AliasConfigurator.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/Configurator/AliasConfigurator.php

use std::sync::Arc;

use symfony_config::Error as ConfigError;

use crate::alias::Alias;
use crate::loader::cfg;
use crate::route_collection::RouteCollectionObject;

/// `AliasConfigurator`: the alias of that name in the collection.
#[derive(Debug)]
pub struct AliasConfigurator {
    collection: Arc<RouteCollectionObject>,
    name: Vec<u8>,
}

impl AliasConfigurator {
    pub(crate) fn new(collection: Arc<RouteCollectionObject>, name: &[u8]) -> Self {
        Self {
            collection,
            name: name.to_vec(),
        }
    }

    /// `deprecate($package, $version, $message)`: whether this alias is
    /// deprecated, which means it should not be referenced anymore.
    ///
    /// # Errors
    ///
    /// A message without `%alias_id%`, or with invalid characters.
    pub fn deprecate(
        &self,
        package: &str,
        version: &str,
        message: &str,
    ) -> Result<&Self, ConfigError> {
        let mut collection = self.collection.lock();
        match collection.alias_mut(&self.name) {
            Some(alias) => {
                alias
                    .set_deprecated(package, version, message)
                    .map_err(cfg)?;
            }
            // The alias left the collection: PHP changes an object no
            // collection holds.
            None => {
                Alias::new(self.name.clone())
                    .set_deprecated(package, version, message)
                    .map_err(cfg)?;
            }
        }
        Ok(self)
    }
}
