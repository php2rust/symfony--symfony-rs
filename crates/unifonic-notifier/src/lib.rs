//! Port of symfony/unifonic-notifier: the `Unifonic` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod unifonic_transport;
pub mod unifonic_transport_factory;

pub use unifonic_transport::UnifonicTransport;
pub use unifonic_transport_factory::UnifonicTransportFactory;
