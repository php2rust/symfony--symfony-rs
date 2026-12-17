//! The Brevo transports and their factory.
//!
//! Upstream: none

mod brevo_api_transport;
mod brevo_smtp_transport;
mod brevo_transport_factory;

pub use brevo_api_transport::BrevoApiTransport;
pub use brevo_smtp_transport::BrevoSmtpTransport;
pub use brevo_transport_factory::BrevoTransportFactory;
