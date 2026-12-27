//! The run-time constructors of the handler of `RemoteEventBundle`
//! (feature `dependency-injection`).
//!
//! Upstream: none

use std::sync::Arc;

use symfony_dependency_injection::bundle_support::service::{
    add_class, add_interfaces, argument, type_error,
};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::object::arc_of;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_messenger::dependency_injection::services::{HandlerObject, declare_handler};

use crate::consumer::CONSUMER_INTERFACE;
use crate::messenger::ConsumeRemoteEventHandler;

/// Declares the constructor of `ConsumeRemoteEventHandler` and the
/// consumer interface to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_interfaces(registry, &[CONSUMER_INTERFACE]);
    add_class(
        registry,
        ConsumeRemoteEventHandler::CLASS,
        &[],
        |arguments| {
            let given = argument(arguments, 0, "consumers");
            let consumers = arc_of::<ServiceLocator>(&given).ok_or_else(|| {
                type_error(
                    ConsumeRemoteEventHandler::CLASS,
                    0,
                    "consumers",
                    "Psr\\Container\\ContainerInterface",
                    &given,
                )
            })?;
            let handler = ConsumeRemoteEventHandler::new(consumers).descriptor();
            Ok(HandlerObject::value(
                ConsumeRemoteEventHandler::CLASS,
                Arc::clone(handler.get_handler()),
            ))
        },
    );
    declare_handler(
        registry,
        ConsumeRemoteEventHandler::CLASS,
        crate::messenger::ConsumeRemoteEventMessage::CLASS,
    );
}
