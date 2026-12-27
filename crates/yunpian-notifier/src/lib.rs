//! Port of symfony/yunpian-notifier: the `Yunpian` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod yunpian_transport;
pub mod yunpian_transport_factory;

pub use yunpian_transport::YunpianTransport;
pub use yunpian_transport_factory::YunpianTransportFactory;
