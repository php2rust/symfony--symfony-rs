//! Port of symfony/iqsms-notifier: the Iqsms SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod iqsms_transport;
pub mod iqsms_transport_factory;

pub use iqsms_transport::IqsmsTransport;
pub use iqsms_transport_factory::IqsmsTransportFactory;
