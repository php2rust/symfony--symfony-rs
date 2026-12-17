//! `Symfony\Component\Mailer\Bridge\Postal\Transport`.
//!
//! Upstream: none

pub mod postal_api_transport;
pub mod postal_transport_factory;

pub use postal_api_transport::PostalApiTransport;
pub use postal_transport_factory::PostalTransportFactory;
