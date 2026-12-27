//! Port of symfony/fake-sms-notifier: the `FakeSms` e-mail and logger
//! transports.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod fake_sms_email_transport;
pub mod fake_sms_logger_transport;
pub mod fake_sms_transport_factory;
pub mod mailer;

pub use fake_sms_email_transport::FakeSmsEmailTransport;
pub use fake_sms_logger_transport::FakeSmsLoggerTransport;
pub use fake_sms_transport_factory::FakeSmsTransportFactory;
