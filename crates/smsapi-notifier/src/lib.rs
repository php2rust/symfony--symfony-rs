//! Port of symfony/smsapi-notifier: the `Smsapi` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod smsapi_transport;
pub mod smsapi_transport_factory;

pub use smsapi_transport::SmsapiTransport;
pub use smsapi_transport_factory::SmsapiTransportFactory;
