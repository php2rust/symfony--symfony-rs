//! Port of Symfony\Contracts\Service\ServiceSubscriberInterface.php: a
//! service that tells the services it needs, which it gets from a
//! PSR-11 service locator.
//!
//! Upstream: symfony/service-contracts ServiceSubscriberInterface.php

use php2rs_compatibility_tools::value::PhpArray;

/// `ServiceSubscriberInterface::class`.
pub const SERVICE_SUBSCRIBER_INTERFACE: &str =
    "Symfony\\Contracts\\Service\\ServiceSubscriberInterface";

/// `ServiceSubscriberInterface`.
pub trait ServiceSubscriberInterface {
    /// `getSubscribedServices()`: the service types, or
    /// `SubscribedService` objects, optionally keyed by the names the
    /// service uses for them.
    ///
    /// * `['logger' => 'Psr\Log\LoggerInterface']`: a required service
    ///   that the object gets as `logger`;
    /// * `['loggers' => 'Psr\Log\LoggerInterface[]']`: an iterable of
    ///   them;
    /// * `['Psr\Log\LoggerInterface']`: short for
    ///   `['Psr\Log\LoggerInterface' => 'Psr\Log\LoggerInterface']`;
    /// * a `?` before the type makes the service optional.
    fn get_subscribed_services() -> PhpArray;
}
