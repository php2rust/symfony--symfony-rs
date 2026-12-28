//! The constructor of the `filesystem` service.
//!
//! The service holds a [`Filesystem`]: Rust code reads it with
//! [`filesystem_of`].
//!
//! Upstream: none

use php2rs_compatibility_tools::value::Value;
use symfony_dependency_injection::bundle_support::service::{Service, add_class};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_filesystem::Filesystem;

/// `Filesystem::class`.
pub const FILESYSTEM: &str = "Symfony\\Component\\Filesystem\\Filesystem";

/// The `Filesystem` that a service value holds.
#[must_use]
pub fn filesystem_of(value: &Value) -> Option<Filesystem> {
    Service::<Filesystem>::of(value).copied()
}

/// Declares the constructor to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_class(registry, FILESYSTEM, &[], |_| {
        Ok(Service::new(FILESYSTEM, Filesystem::new())
            .with_clone(|filesystem| *filesystem)
            .into_value())
    });
}
