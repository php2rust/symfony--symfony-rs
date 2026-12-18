//! The Mailjet transports and their factory.
//!
//! Upstream: none

mod mailjet_api_transport;
mod mailjet_smtp_transport;
mod mailjet_transport_factory;

pub use mailjet_api_transport::MailjetApiTransport;
pub use mailjet_smtp_transport::MailjetSmtpTransport;
pub use mailjet_transport_factory::MailjetTransportFactory;
