//! The constructor of the transport factory that `MessengerBundle` defines
//! as a service (feature `dependency-injection`).
//!
//! Upstream: none

use std::sync::Arc;

use symfony_dependency_injection::bundle_support::service::argument;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::logger_object::logger_of;
use symfony_messenger::dependency_injection::services::add_transport_factory;

use crate::transport::AmazonSqsTransportFactory;

/// Gives `registry` the transport factory.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory(registry, AmazonSqsTransportFactory::CLASS, |arguments| {
        let logger = argument(arguments, 0, "logger");
        Arc::new(AmazonSqsTransportFactory::new(logger_of(&logger), None))
    });
}
