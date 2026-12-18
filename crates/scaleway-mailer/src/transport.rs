//! `Symfony\Component\Mailer\Bridge\Scaleway\Transport`.
//!
//! Upstream: none

pub mod scaleway_api_transport;
pub mod scaleway_smtp_transport;
pub mod scaleway_transport_factory;

pub use scaleway_api_transport::ScalewayApiTransport;
pub use scaleway_smtp_transport::ScalewaySmtpTransport;
pub use scaleway_transport_factory::ScalewayTransportFactory;
