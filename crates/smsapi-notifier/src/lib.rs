//! Port of symfony/smsapi-notifier: the `Smsapi` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod smsapi_transport;
pub mod smsapi_transport_factory;

pub use smsapi_transport::SmsapiTransport;
pub use smsapi_transport_factory::SmsapiTransportFactory;
