//! The Mailtrap transports and their factory.
//!
//! Upstream: none

mod mailtrap_api_transport;
mod mailtrap_smtp_transport;
mod mailtrap_transport_factory;

pub use mailtrap_api_transport::MailtrapApiTransport;
pub use mailtrap_smtp_transport::MailtrapSmtpTransport;
pub use mailtrap_transport_factory::MailtrapTransportFactory;
