//! Port of symfony/service-contracts: the interfaces and attributes that
//! services and containers share.
//!
//! A PHP interface is a Rust trait here, and each one's class name is a
//! constant, for the `instanceof` checks that the container's compiler
//! passes make on class metadata. The attributes are plain data types:
//! what `newInstance()` gives.
//!
//! `ServiceLocatorTrait` and `ServiceMethodsSubscriberTrait` (and the
//! deprecated `ServiceSubscriberTrait`) need the container's class
//! metadata, so they are in `symfony-dependency-injection`, which uses
//! them.
//!
//! Upstream: none

pub mod attribute;
pub mod container_provider_interface;
pub mod reset_interface;
pub mod service_collection_interface;
pub mod service_provider_interface;
pub mod service_subscriber_interface;
pub mod shutdown_interface;

pub use container_provider_interface::{ContainerAwareInterface, ContainerProviderInterface};
pub use reset_interface::ResetInterface;
pub use service_collection_interface::ServiceCollectionInterface;
pub use service_provider_interface::ServiceProviderInterface;
pub use service_subscriber_interface::ServiceSubscriberInterface;
pub use shutdown_interface::ShutdownInterface;
