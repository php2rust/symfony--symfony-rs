//! Port of symfony/sinch-notifier: the `Sinch` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod sinch_transport;
pub mod sinch_transport_factory;

pub use sinch_transport::SinchTransport;
pub use sinch_transport_factory::SinchTransportFactory;
