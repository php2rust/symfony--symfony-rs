//! The `EventListener` namespace, and its classes for a container's
//! class registry ([`register_classes`]).
//!
//! Upstream: none

pub mod suggest_missing_package_subscriber;

use std::sync::Arc;

pub use suggest_missing_package_subscriber::SuggestMissingPackageSubscriber;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_event_dispatcher::dependency_injection::CallableObject;

/// `Symfony\Component\EventDispatcher\EventSubscriberInterface`.
const EVENT_SUBSCRIBER_INTERFACE: &str =
    "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface";

/// Declares to `registry` the listener classes with their constructors,
/// which give the listener objects an event dispatcher calls.
pub fn register_classes(registry: &mut ClassRegistry) {
    registry.add_implementation(
        ClassMetadata::class(suggest_missing_package_subscriber::CLASS)
            .with_interfaces(&[EVENT_SUBSCRIBER_INTERFACE])
            .with_constructor(|_| {
                Ok(
                    CallableObject::subscriber(Arc::new(SuggestMissingPackageSubscriber::new()))
                        .into_value(),
                )
            }),
    );
}
