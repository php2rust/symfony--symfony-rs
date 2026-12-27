//! Port of symfony/simple-textin-notifier: the `SimpleTexting` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod simple_textin_transport;
pub mod simple_textin_transport_factory;

pub use simple_textin_transport::SimpleTextinTransport;
pub use simple_textin_transport_factory::SimpleTextinTransportFactory;
