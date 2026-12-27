//! Port of symfony/smsense-notifier: the `SMSense` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod smsense_transport;
pub mod smsense_transport_factory;

pub use smsense_transport::SmsenseTransport;
pub use smsense_transport_factory::SmsenseTransportFactory;
