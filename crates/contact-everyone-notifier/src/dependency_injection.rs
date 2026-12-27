//! The constructor of the transport factory, which `NotifierBundle` defines as
//! a service (feature `dependency-injection`).
//!
//! Upstream: none

use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_notifier::dependency_injection::add_transport_factory;

use crate::ContactEveryoneTransportFactory;

const FACTORY: &str =
    "Symfony\\Component\\Notifier\\Bridge\\ContactEveryone\\ContactEveryoneTransportFactory";

/// Gives `registry` the classes of the bridge.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory(registry, FACTORY, ContactEveryoneTransportFactory::new);
}
