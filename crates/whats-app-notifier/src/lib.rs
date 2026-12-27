//! Port of symfony/whats-app-notifier: the `WhatsApp` chat transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod whats_app_options;
pub mod whats_app_transport;
pub mod whats_app_transport_factory;

pub use whats_app_options::WhatsAppOptions;
pub use whats_app_transport::WhatsAppTransport;
pub use whats_app_transport_factory::WhatsAppTransportFactory;
