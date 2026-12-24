//! Port of Symfony\Contracts\Service\ServiceCollectionInterface.php: a
//! service provider that can also count and iterate its services.
//!
//! Upstream: symfony/service-contracts ServiceCollectionInterface.php

use php2rs_compatibility_tools::value::Value;

use crate::ServiceProviderInterface;

/// `ServiceCollectionInterface::class`.
pub const SERVICE_COLLECTION_INTERFACE: &str =
    "Symfony\\Contracts\\Service\\ServiceCollectionInterface";

/// `ServiceCollectionInterface`: a `ServiceProviderInterface` that is
/// `\Countable` and `\IteratorAggregate<string, T>`.
pub trait ServiceCollectionInterface: ServiceProviderInterface {
    /// `count()`.
    fn count(&self) -> usize;

    /// `getIterator()`: the services keyed by their ids, in order.
    fn get_iterator(&self) -> Box<dyn Iterator<Item = (Vec<u8>, Value)> + '_>;
}
