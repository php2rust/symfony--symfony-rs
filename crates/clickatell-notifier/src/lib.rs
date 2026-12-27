//! Port of symfony/clickatell-notifier: the Clickatell SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod clickatell_transport;
pub mod clickatell_transport_factory;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;

pub use clickatell_transport::ClickatellTransport;
pub use clickatell_transport_factory::ClickatellTransportFactory;
