//! Port of symfony/vonage-notifier: the `Vonage` SMS transport and webhook.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod vonage_transport;
pub mod vonage_transport_factory;
pub mod webhook;

pub use vonage_transport::VonageTransport;
pub use vonage_transport_factory::VonageTransportFactory;
