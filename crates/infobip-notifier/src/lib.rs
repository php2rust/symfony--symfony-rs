//! Port of symfony/infobip-notifier: the Infobip SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod infobip_transport;
pub mod infobip_transport_factory;

pub use infobip_transport::InfobipTransport;
pub use infobip_transport_factory::InfobipTransportFactory;
