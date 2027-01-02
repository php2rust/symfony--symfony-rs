//! The Mandrill transports and their factory.
//!
//! Upstream: none

mod mandrill_api_transport;
mod mandrill_headers_trait;
mod mandrill_http_transport;
mod mandrill_smtp_transport;
mod mandrill_transport_factory;

pub use mandrill_api_transport::MandrillApiTransport;
pub use mandrill_headers_trait::{add_mandrill_headers, add_tracking_headers};
pub use mandrill_http_transport::MandrillHttpTransport;
pub use mandrill_smtp_transport::MandrillSmtpTransport;
pub use mandrill_transport_factory::MandrillTransportFactory;
