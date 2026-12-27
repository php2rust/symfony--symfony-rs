//! Port of symfony/brevo-notifier: the Brevo SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod brevo_options;
pub mod brevo_transport;
pub mod brevo_transport_factory;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;

pub use brevo_options::BrevoOptions;
pub use brevo_transport::BrevoTransport;
pub use brevo_transport_factory::BrevoTransportFactory;
