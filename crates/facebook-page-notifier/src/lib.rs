//! Port of symfony/facebook-page-notifier: the Facebook Page chat transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod facebook_page_options;
pub mod facebook_page_transport;
pub mod facebook_page_transport_factory;

pub use facebook_page_options::FacebookPageOptions;
pub use facebook_page_transport::FacebookPageTransport;
pub use facebook_page_transport_factory::FacebookPageTransportFactory;
