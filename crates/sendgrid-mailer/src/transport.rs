//! The Sendgrid transports and their factory.
//!
//! Upstream: none

mod sendgrid_api_transport;
mod sendgrid_smtp_transport;
mod sendgrid_transport_factory;

pub use sendgrid_api_transport::SendgridApiTransport;
pub use sendgrid_smtp_transport::SendgridSmtpTransport;
pub use sendgrid_transport_factory::SendgridTransportFactory;
