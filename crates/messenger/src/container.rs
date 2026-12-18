//! A PSR-11 container of one kind of service: what messenger reads its
//! buses and senders from (`$container->has($id)`, `->get($id)`).
//!
//! PHP's container holds any value; here a container holds services of
//! one Rust type, so that no caller has to cast them back.
//!
//! Upstream: symfony/service-contracts ServiceProviderInterface.php

use std::fmt;
use std::sync::Arc;

/// `Psr\Container\ContainerInterface` for services of type `T`.
pub trait ContainerInterface<T: ?Sized>: Send + Sync {
    /// `has($id)`.
    fn has(&self, id: &str) -> bool;

    /// `get($id)`: the service, or `None` where PHP throws
    /// `NotFoundExceptionInterface`.
    fn get(&self, id: &str) -> Option<Arc<T>>;
}

/// A container of named services, as the DI component's `Container` with
/// `set()` calls.
pub struct ServiceMap<T: ?Sized>(pub Vec<(String, Arc<T>)>);

impl<T: ?Sized> Default for ServiceMap<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T: ?Sized> Clone for ServiceMap<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T: ?Sized> fmt::Debug for ServiceMap<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.0.iter().map(|(id, _)| id))
            .finish()
    }
}

impl<T: ?Sized> ServiceMap<T> {
    /// `$container->set($id, $service)`.
    pub fn set(&mut self, id: impl Into<String>, service: Arc<T>) {
        let id = id.into();
        match self.0.iter_mut().find(|(name, _)| *name == id) {
            Some((_, slot)) => *slot = service,
            None => self.0.push((id, service)),
        }
    }
}

impl<T: ?Sized + Send + Sync> ContainerInterface<T> for ServiceMap<T> {
    fn has(&self, id: &str) -> bool {
        self.0.iter().any(|(name, _)| name == id)
    }

    fn get(&self, id: &str) -> Option<Arc<T>> {
        self.0
            .iter()
            .find(|(name, _)| name == id)
            .map(|(_, service)| Arc::clone(service))
    }
}

/// `Symfony\Contracts\Service\ServiceProviderInterface` for services of
/// type `T`: a container that lists its ids.
pub trait ServiceProviderInterface<T: ?Sized>: ContainerInterface<T> {
    /// The keys of `getProvidedServices()`, in order.
    fn get_provided_services(&self) -> Vec<String>;
}

impl<T: ?Sized + Send + Sync> ServiceProviderInterface<T> for ServiceMap<T> {
    fn get_provided_services(&self) -> Vec<String> {
        self.0.iter().map(|(id, _)| id.clone()).collect()
    }
}
