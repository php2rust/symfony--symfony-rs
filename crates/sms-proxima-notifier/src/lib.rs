//! Port of symfony/sms-proxima-notifier: the SMS Proxima texter transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod sms_proxima_options;
pub mod sms_proxima_transport;
pub mod sms_proxima_transport_factory;

pub use sms_proxima_options::SmsProximaOptions;
pub use sms_proxima_transport::SmsProximaTransport;
pub use sms_proxima_transport_factory::SmsProximaTransportFactory;
