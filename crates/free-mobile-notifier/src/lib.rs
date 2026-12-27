//! Port of symfony/free-mobile-notifier: the Free Mobile SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod free_mobile_transport;
pub mod free_mobile_transport_factory;

pub use free_mobile_transport::FreeMobileTransport;
pub use free_mobile_transport_factory::FreeMobileTransportFactory;
