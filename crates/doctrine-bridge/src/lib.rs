//! Port of the symfony/doctrine-bridge component: Doctrine for Symfony
//! (the manager registry, forms, validation, security and the container's
//! Doctrine services).
//!
//! Upstream: none

pub mod argument_resolver;
pub mod attribute;
pub mod cache_warmer;
pub mod collection_classes;
pub mod container_aware_event_manager;
pub mod data_collector;
pub mod dependency_injection;
pub mod entity_classes;
pub mod entity_property_writer;
pub mod form;
pub mod id_generator;
pub mod manager_registry;
pub mod manager_registry_object;
#[cfg(feature = "messenger")]
pub mod messenger;
pub mod middleware;
#[cfg(feature = "object-mapper")]
pub mod object_mapper;
pub mod property_info;
pub mod schema_listener;
#[cfg(feature = "security")]
pub mod security;
#[cfg(feature = "serializer")]
pub mod serializer;
pub mod test;
pub mod types;
pub mod validator;
