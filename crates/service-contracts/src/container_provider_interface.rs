//! Port of Symfony\Contracts\Service\ContainerProviderInterface.php and
//! its deprecated alias ContainerAwareInterface.php: an object that
//! exposes a service container.
//!
//! Upstream: symfony/service-contracts ContainerProviderInterface.php ContainerAwareInterface.php

use std::sync::Arc;

use psr_container::ContainerInterface;

/// `ContainerProviderInterface::class`.
pub const CONTAINER_PROVIDER_INTERFACE: &str =
    "Symfony\\Contracts\\Service\\ContainerProviderInterface";

/// `ContainerAwareInterface::class`.
pub const CONTAINER_AWARE_INTERFACE: &str = "Symfony\\Contracts\\Service\\ContainerAwareInterface";

/// `ContainerProviderInterface`.
pub trait ContainerProviderInterface {
    /// `getContainer()`.
    fn get_container(&self) -> Arc<dyn ContainerInterface>;
}

/// `ContainerAwareInterface`, deprecated upstream: use
/// [`ContainerProviderInterface`].
pub trait ContainerAwareInterface: ContainerProviderInterface {}
