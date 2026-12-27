//! Port of symfony/light-sms-notifier: the `LightSms` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod light_sms_transport;
pub mod light_sms_transport_factory;

pub use light_sms_transport::LightSmsTransport;
pub use light_sms_transport_factory::LightSmsTransportFactory;
