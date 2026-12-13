//! Port of Symfony\Bridge\Doctrine\ManagerRegistry: a Doctrine manager
//! registry whose connections and managers are container services.
//!
//! The abstract class is a struct over a [`ManagerContainer`] (the
//! `$container` property); `DoctrineBundle`'s `Registry` builds it.
//!
//! `resetService()`: upstream resets a lazy manager service in place
//! (PHP lazy objects keep the manager's identity). Rust has no lazy
//! objects; the container's [`ManagerContainer::reset()`] does what
//! resetting means there (the next `get()` builds a new manager).
//! `ManagerRegistryTest` (PHP lazy ghosts and proxies) is not ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge ManagerRegistry.php

use std::fmt;
use std::sync::Arc;

use php_value::Thrown;
use php2rust_doctrine_persistence::{AbstractManagerRegistry, ManagerRegistryState, Service};

/// The container of a [`ManagerRegistry`]'s services.
pub trait ManagerContainer: Send + Sync {
    /// `$container->get($id)`.
    fn get(&self, id: &str) -> Result<Service, Thrown>;

    /// `$container->initialized($id)`.
    fn initialized(&self, id: &str) -> bool;

    /// Resets the manager service `id`, built before.
    fn reset(&self, id: &str);
}

/// `abstract class ManagerRegistry extends AbstractManagerRegistry`.
#[derive(Clone)]
pub struct ManagerRegistry {
    state: ManagerRegistryState,
    container: Arc<dyn ManagerContainer>,
}

impl fmt::Debug for ManagerRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ManagerRegistry")
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl ManagerRegistry {
    /// `ManagerRegistry::class`.
    pub const CLASS: &'static str = "Symfony\\Bridge\\Doctrine\\ManagerRegistry";

    /// `parent::__construct(...)` with `$this->container = $container`.
    pub fn new(state: ManagerRegistryState, container: Arc<dyn ManagerContainer>) -> Self {
        Self { state, container }
    }

    /// `$this->container`.
    pub fn container(&self) -> &Arc<dyn ManagerContainer> {
        &self.container
    }
}

impl AbstractManagerRegistry for ManagerRegistry {
    fn registry_state(&self) -> &ManagerRegistryState {
        &self.state
    }

    fn get_service(&self, name: &str) -> Result<Service, Thrown> {
        self.container.get(name)
    }

    fn reset_service(&self, name: &str) {
        if !self.container.initialized(name) {
            return;
        }
        self.container.reset(name);
    }
}
