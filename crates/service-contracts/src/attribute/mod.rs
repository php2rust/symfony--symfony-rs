//! The attributes of `Symfony\Contracts\Service\Attribute`.
//!
//! Upstream: none

pub mod required;
pub mod subscribed_service;

pub use required::Required;
pub use subscribed_service::SubscribedService;
