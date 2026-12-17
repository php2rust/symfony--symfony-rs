//! The Mailomat transports and their factory.
//!
//! Upstream: none

mod mailomat_api_transport;
mod mailomat_smtp_transport;
mod mailomat_transport_factory;

pub use mailomat_api_transport::MailomatApiTransport;
pub use mailomat_smtp_transport::MailomatSmtpTransport;
pub use mailomat_transport_factory::MailomatTransportFactory;
