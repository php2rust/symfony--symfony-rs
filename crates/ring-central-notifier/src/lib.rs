//! Port of symfony/ring-central-notifier: the `RingCentral` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod ring_central_options;
pub mod ring_central_transport;
pub mod ring_central_transport_factory;

pub use ring_central_options::RingCentralOptions;
pub use ring_central_transport::RingCentralTransport;
pub use ring_central_transport_factory::RingCentralTransportFactory;
