//! The constructor of the factory that `KeyManagementBundle` defines as a
//! service (feature `dependency-injection`).
//!
//! Upstream: none

use std::sync::Arc;

use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_key_management::dependency_injection::services::register_factory;

use crate::KmipKmsFactory;

/// Gives `registry` the factory of the KMIP clients.
pub fn register_classes(registry: &mut ClassRegistry) {
    register_factory(registry, KmipKmsFactory::CLASS, |_| {
        Ok(Arc::new(KmipKmsFactory))
    });
}
