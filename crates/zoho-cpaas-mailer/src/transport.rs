//! The Zoho `CPaaS` transports and their factory.
//!
//! Upstream: none

mod zoho_cpaas_api_transport;
mod zoho_cpaas_smtp_transport;
mod zoho_cpaas_transport_factory;

pub use zoho_cpaas_api_transport::ZohoCpaasApiTransport;
pub use zoho_cpaas_smtp_transport::{Server, ZohoCpaasSmtpTransport};
pub use zoho_cpaas_transport_factory::ZohoCpaasTransportFactory;
