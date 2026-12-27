//! Port of symfony/orange-sms-notifier: the Orange SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod orange_sms_transport;
pub mod orange_sms_transport_factory;

pub use orange_sms_transport::OrangeSmsTransport;
pub use orange_sms_transport_factory::OrangeSmsTransportFactory;
