//! Port of AliasConfigurator.php: `$services->alias('id', 'target')`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Loader/Configurator/AliasConfigurator.php

use super::ServicesConfigurator;
use super::traits::Configurator;
use crate::alias::Alias;
use crate::definition::Definition;
use crate::exception::Result;

/// `AliasConfigurator`: its `$definition` is the `Alias`.
pub struct AliasConfigurator {
    parent: ServicesConfigurator,
    alias: Alias,
}

impl AliasConfigurator {
    pub const FACTORY: &'static str = "alias";

    pub(crate) fn new(parent: ServicesConfigurator, alias: Alias) -> Self {
        Self { parent, alias }
    }

    /// `deprecate($package, $version, $message)`.
    pub fn deprecate(self, package: &str, version: &str, message: &str) -> Result<Self> {
        self.alias.set_deprecated(package, version, message)?;
        Ok(self)
    }

    /// `public()`.
    #[must_use]
    pub fn public(self) -> Self {
        self.alias.set_public(true);
        self
    }

    /// `private()`.
    #[must_use]
    pub fn private(self) -> Self {
        self.alias.set_public(false);
        self
    }
}

impl Configurator for AliasConfigurator {
    fn definition(&self, method: &str) -> Result<Definition> {
        // No trait of this crate's own reaches here: the alias methods
        // are above.
        Err(super::definition_taken(method))
    }

    fn replace_definition(&mut self, _definition: Definition) {}

    fn id(&self) -> Option<String> {
        None
    }

    fn services(&self) -> Option<ServicesConfigurator> {
        Some(self.parent.clone())
    }
}

service_configurator_methods!(AliasConfigurator);
