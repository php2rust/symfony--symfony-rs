//! Port of symfony/mailjet-notifier: the `Mailjet` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod mailjet_transport;
pub mod mailjet_transport_factory;

pub use mailjet_transport::MailjetTransport;
pub use mailjet_transport_factory::MailjetTransportFactory;
