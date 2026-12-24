//! Port of Symfony\Contracts\Service\ServiceProviderInterface.php: a
//! PSR-11 container that tells the ids and the types of its services.
//!
//! Upstream: symfony/service-contracts ServiceProviderInterface.php

use php2rs_compatibility_tools::value::PhpArray;
use psr_container::ContainerInterface;

/// `ServiceProviderInterface::class`.
pub const SERVICE_PROVIDER_INTERFACE: &str =
    "Symfony\\Contracts\\Service\\ServiceProviderInterface";

/// `ServiceProviderInterface`.
pub trait ServiceProviderInterface: ContainerInterface {
    /// `getProvidedServices()`: the service types keyed by the service
    /// ids: `['logger' => 'Psr\Log\LoggerInterface']`, `['foo' => '?']`
    /// for a service of no given type, `['bar' => '?Bar\Baz']` for a
    /// service of type `Bar\Baz` or `null`.
    fn get_provided_services(&self) -> PhpArray;
}
