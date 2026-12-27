//! Port of symfony/turbo-sms-notifier: the `TurboSMS` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod turbo_sms_transport;
pub mod turbo_sms_transport_factory;

pub use turbo_sms_transport::TurboSmsTransport;
pub use turbo_sms_transport_factory::TurboSmsTransportFactory;
