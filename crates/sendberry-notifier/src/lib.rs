//! Port of symfony/sendberry-notifier: the Sendberry SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod sendberry_transport;
pub mod sendberry_transport_factory;

pub use sendberry_transport::SendberryTransport;
pub use sendberry_transport_factory::SendberryTransportFactory;
