//! The constructor of the transport factory, which `MailerBundle` defines
//! as a service (feature `dependency-injection`).
//!
//! Upstream: none

use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_mailer::dependency_injection::add_transport_factory;

use crate::transport::MicrosoftGraphTransportFactory;

const FACTORY: &str =
    "Symfony\\Component\\Mailer\\Bridge\\MicrosoftGraph\\Transport\\MicrosoftGraphTransportFactory";

/// Gives `registry` the classes of the bridge.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory(registry, FACTORY, MicrosoftGraphTransportFactory::new);
}
