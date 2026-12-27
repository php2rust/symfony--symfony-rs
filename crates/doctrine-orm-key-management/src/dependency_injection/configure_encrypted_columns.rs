//! Port of DependencyInjection/ConfigureEncryptedColumns.php: the
//! configurator of an entity manager that has columns without a key.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-orm-key-management DependencyInjection/ConfigureEncryptedColumns.php

use std::fmt;
use std::sync::Arc;

use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use symfony_key_management::exception::Result;

use crate::event_listener::EncryptedColumnListener;

/// The configurator that the entity manager had before.
pub type PreviousConfigurator =
    Arc<dyn Fn(&Arc<dyn EntityManagerInterface>) -> Result<()> + Send + Sync>;

/// `class ConfigureEncryptedColumns`: runs the configurator that the entity
/// manager had, then registers the types of its encrypted columns.
#[derive(Clone)]
pub struct ConfigureEncryptedColumns {
    listener: Arc<EncryptedColumnListener>,
    name: String,
    previous: Option<PreviousConfigurator>,
}

impl fmt::Debug for ConfigureEncryptedColumns {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConfigureEncryptedColumns")
            .field("listener", &self.listener)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl ConfigureEncryptedColumns {
    /// `ConfigureEncryptedColumns::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\Bridge\\DoctrineOrm\\DependencyInjection\\ConfigureEncryptedColumns";

    /// `new ConfigureEncryptedColumns($listener, $name, $previous)`.
    #[must_use]
    pub fn new(
        listener: Arc<EncryptedColumnListener>,
        name: impl Into<String>,
        previous: Option<PreviousConfigurator>,
    ) -> Self {
        Self {
            listener,
            name: name.into(),
            previous,
        }
    }

    /// `__invoke($manager)`.
    ///
    /// # Errors
    ///
    /// What the previous configurator or
    /// [`EncryptedColumnListener::register`] throws.
    pub fn invoke(&self, manager: &Arc<dyn EntityManagerInterface>) -> Result<()> {
        if let Some(previous) = &self.previous {
            previous(manager)?;
        }
        self.listener.register(manager, &self.name)
    }
}
