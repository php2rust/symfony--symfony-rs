//! Port of symfony/smsbox-notifier: the `Smsbox` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod enums;
pub mod smsbox_options;
pub mod smsbox_transport;
pub mod smsbox_transport_factory;
pub mod webhook;

pub use smsbox_options::SmsboxOptions;
pub use smsbox_transport::SmsboxTransport;
pub use smsbox_transport_factory::SmsboxTransportFactory;
