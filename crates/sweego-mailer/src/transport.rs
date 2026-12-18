//! The Sweego transports and their factory.
//!
//! Upstream: none

mod sweego_api_transport;
mod sweego_smtp_transport;
mod sweego_transport_factory;

pub use sweego_api_transport::SweegoApiTransport;
pub use sweego_smtp_transport::SweegoSmtpTransport;
pub use sweego_transport_factory::SweegoTransportFactory;
