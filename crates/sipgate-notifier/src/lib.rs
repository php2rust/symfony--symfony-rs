//! Port of symfony/sipgate-notifier: the `Sipgate` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod sipgate_transport;
pub mod sipgate_transport_factory;

pub use sipgate_transport::SipgateTransport;
pub use sipgate_transport_factory::SipgateTransportFactory;
