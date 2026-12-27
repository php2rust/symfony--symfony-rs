//! `Symfony\Component\Mailer\Bridge\Google\Transport`.
//!
//! Upstream: none

pub mod gmail_api_transport;
pub mod gmail_smtp_transport;
pub mod gmail_transport_factory;

pub use gmail_api_transport::GmailApiTransport;
pub use gmail_smtp_transport::GmailSmtpTransport;
pub use gmail_transport_factory::GmailTransportFactory;
