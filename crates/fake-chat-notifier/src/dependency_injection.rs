//! The constructor of the transport factory, which `NotifierBundle` defines as
//! a service (feature `dependency-injection`).
//!
//! Upstream: none

use std::sync::Arc;

use symfony_dependency_injection::bundle_support::service::argument;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::logger_object::logger_of;
use symfony_mailer::dependency_injection::mailer_of;
use symfony_notifier::dependency_injection::{
    add_transport_factory_with, client_argument, dispatcher_argument,
};

use crate::FakeChatTransportFactory;

const FACTORY: &str = "Symfony\\Component\\Notifier\\Bridge\\FakeChat\\FakeChatTransportFactory";

/// Gives `registry` the classes of the bridge.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory_with(registry, FACTORY, |arguments| {
        Arc::new(FakeChatTransportFactory::new(
            mailer_of(&argument(arguments, 0, "mailer")),
            logger_of(&argument(arguments, 1, "logger")),
            dispatcher_argument(arguments, 2),
            client_argument(arguments, 3),
        ))
    });
}
