//! `Symfony\Component\Mailer\Bridge\Azure\Transport`.
//!
//! Upstream: none

pub mod azure_api_transport;
pub mod azure_transport_factory;

pub use azure_api_transport::AzureApiTransport;
pub use azure_transport_factory::AzureTransportFactory;
