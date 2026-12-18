//! The Resend transports and their factory.
//!
//! Upstream: none

mod resend_api_transport;
mod resend_smtp_transport;
mod resend_transport_factory;

pub use resend_api_transport::ResendApiTransport;
pub use resend_smtp_transport::ResendSmtpTransport;
pub use resend_transport_factory::ResendTransportFactory;
