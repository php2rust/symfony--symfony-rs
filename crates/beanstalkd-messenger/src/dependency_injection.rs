//! The constructor of the transport factory that `MessengerBundle` defines
//! as a service (feature `dependency-injection`).
//!
//! Upstream: none

use std::sync::Arc;

use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_messenger::dependency_injection::services::add_transport_factory;

use crate::transport::BeanstalkdTransportFactory;

/// Gives `registry` the transport factory.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory(registry, BeanstalkdTransportFactory::CLASS, |_| {
        Arc::new(BeanstalkdTransportFactory::new())
    });
}
