//! Port of Symfony\Bridge\Doctrine\ManagerRegistry: a Doctrine manager
//! registry whose connections and managers are container services.
//!
//! The abstract class is a struct over a [`ManagerContainer`] (the
//! `$container` property); `DoctrineBundle`'s `Registry` builds it.
//!
//! `resetService()`: the container's [`ManagerContainer::reset()`]. On a
//! dependency-injection [`Container`] (a compiled one), it is
//! [`reset_container_service()`]: the manager service is reset in place
//! as a lazy proxy of a new manager, so it keeps its identity, as PHP's
//! lazy objects do. The DI crate's lazy objects are always proxies (no
//! ghosts, and no var-exporter `LazyObjectInterface` proxies), so the
//! proxy branch does the work of the others.
//!
//! `AbstractManagerRegistry::resetService()` of doctrine/persistence (Rust)
//! returns nothing, so `resetManager()` cannot throw the `LogicException`
//! of a manager that cannot be reset: the manager stays as it was.
//! [`ManagerRegistry::try_reset_service()`] gives the error.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge ManagerRegistry.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rust_doctrine_persistence::{AbstractManagerRegistry, ManagerRegistryState, Service};
use symfony_dependency_injection::service_object::{
    initialize_lazy_object, is_uninitialized_lazy_object, reset_as_lazy_proxy,
};
use symfony_dependency_injection::{Container, InvalidBehavior};

/// The container of a [`ManagerRegistry`]'s services.
pub trait ManagerContainer: Send + Sync {
    /// `$container->get($id)`.
    fn get(&self, id: &str) -> Result<Service, Thrown>;

    /// `$container->initialized($id)`.
    fn initialized(&self, id: &str) -> bool;

    /// Resets the manager service `id`, built before.
    fn reset(&self, id: &str) -> Result<(), Thrown>;
}

/// The error of the dependency-injection crate as PHP throws it.
fn thrown(e: &symfony_dependency_injection::Error) -> Thrown {
    Thrown::new(e.class(), e.message(), e.code())
}

/// `resetService($name)` on the dependency-injection `$container`, after
/// its `initialized()` check: the manager becomes a lazy proxy of a new
/// manager (`$factory(true)`, or the real instance of the new lazy
/// object it gives).
pub fn reset_container_service(container: &Container, name: &str) -> Result<(), Thrown> {
    let manager = container
        .get(name, InvalidBehavior::Exception)
        .map_err(|e| thrown(&e))?
        .unwrap_or_default();

    if is_uninitialized_lazy_object(&manager) {
        return Ok(());
    }

    // The factory of a lazy service returns a new uninitialized lazy object, while the one of a non-lazy service builds it right away
    let instance = container
        .create_service_again(name)
        .map_err(|e| thrown(&e))?;

    let reset = if is_uninitialized_lazy_object(&instance) {
        reset_as_lazy_proxy(&manager, move || initialize_lazy_object(&instance))
    } else {
        // A non-lazy manager cannot be rebuilt in place, so it forwards to the new instance instead
        reset_as_lazy_proxy(&manager, move || Ok::<Value, _>(instance.clone()))
    };
    reset.map_err(|e| {
        let mut logic = Thrown::new(
            "LogicException",
            format!(
                "Resetting a non-lazy manager service is not supported. Declare the \"{name}\" service as lazy."
            ),
            0,
        );
        logic.previous = Some(Box::new(thrown(&e)));
        logic
    })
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

    /// `resetService($name)`, with its error.
    pub fn try_reset_service(&self, name: &str) -> Result<(), Thrown> {
        if !self.container.initialized(name) {
            return Ok(());
        }
        self.container.reset(name)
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
        // doctrine/persistence's `resetService()` returns nothing: an
        // error leaves the manager as it was (see the module docs).
        let _ = self.try_reset_service(name);
    }
}
