//! Port of the symfony/doctrine-bridge component: Doctrine for Symfony
//! (the manager registry, forms, validation, security and the container's
//! Doctrine services).
//!
//! Upstream: none

pub mod argument_resolver;
pub mod attribute;
pub mod cache_warmer;
pub mod container_aware_event_manager;
pub mod data_collector;
pub mod dependency_injection;
pub mod entity_property_writer;
pub mod form;
pub mod id_generator;
pub mod manager_registry;
pub mod manager_registry_object;
#[cfg(feature = "messenger")]
pub mod messenger;
pub mod middleware;
pub mod property_info;
#[cfg(feature = "security")]
pub mod schema_listener;
pub mod security;
pub mod test;
pub mod types;
pub mod validator;
