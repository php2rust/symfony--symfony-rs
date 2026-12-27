//! The constructor of the factory that `KeyManagementBundle` defines as a
//! service (feature `dependency-injection`).
//!
//! Upstream: none

use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_key_management::dependency_injection::services::register_http_factory;

use crate::GoogleCloudKmsFactory;

/// Gives `registry` the factory, which takes the HTTP client of the
/// application.
pub fn register_classes(registry: &mut ClassRegistry) {
    register_http_factory(
        registry,
        GoogleCloudKmsFactory::CLASS,
        GoogleCloudKmsFactory::new,
    );
}
