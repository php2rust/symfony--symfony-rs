//! The constructor of the transport factory, which `NotifierBundle` defines as
//! a service (feature `dependency-injection`).
//!
//! Upstream: none

use std::sync::Arc;

use symfony_clock::object::clock_of;
use symfony_dependency_injection::bundle_support::service::argument;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::logger_object::logger_of;
use symfony_notifier::dependency_injection::{
    add_transport_factory_with, client_argument, dispatcher_argument,
};

use crate::BlueskyTransportFactory;

const FACTORY: &str = "Symfony\\Component\\Notifier\\Bridge\\Bluesky\\BlueskyTransportFactory";

/// Gives `registry` the classes of the bridge.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory_with(registry, FACTORY, |arguments| {
        Arc::new(BlueskyTransportFactory::new(
            dispatcher_argument(arguments, 0),
            client_argument(arguments, 1),
            logger_of(&argument(arguments, 2, "logger")),
            clock_of(&argument(arguments, 3, "clock")),
        ))
    });
}
