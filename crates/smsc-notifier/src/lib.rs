//! Port of symfony/smsc-notifier: the `SMSC` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod smsc_transport;
pub mod smsc_transport_factory;

pub use smsc_transport::SmscTransport;
pub use smsc_transport_factory::SmscTransportFactory;
