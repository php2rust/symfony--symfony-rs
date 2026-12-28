//! The constructor of the transport factory that `MessengerBundle` defines
//! as a service (feature `dependency-injection`).
//!
//! Upstream: none

use std::sync::Arc;

use symfony_clock::PsrClockInterface;
use symfony_clock::object::clock_of;
use symfony_dependency_injection::bundle_support::service::argument;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_messenger::dependency_injection::services::add_transport_factory;

use crate::transport::MongoDbTransportFactory;

/// Gives `registry` the transport factory.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory(registry, MongoDbTransportFactory::CLASS, |arguments| {
        let clock = argument(arguments, 0, "clock");
        Arc::new(MongoDbTransportFactory::new(
            clock_of(&clock).map(|clock| clock as Arc<dyn PsrClockInterface>),
        ))
    });
}
