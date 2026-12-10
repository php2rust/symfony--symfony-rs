//! The `Command` namespace: the bundle's console commands, and their
//! constructors for a container's class registry.
//!
//! Upstream: none

pub mod cache_warmup_command;

use symfony_dependency_injection::class_metadata::ClassRegistry;

/// The constructors of the ported commands.
pub fn register_classes(registry: &mut ClassRegistry) {
    cache_warmup_command::register_classes(registry);
}
