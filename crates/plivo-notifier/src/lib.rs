//! Port of symfony/plivo-notifier: the Plivo SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod plivo_options;
pub mod plivo_transport;
pub mod plivo_transport_factory;

pub use plivo_options::PlivoOptions;
pub use plivo_transport::PlivoTransport;
pub use plivo_transport_factory::PlivoTransportFactory;
