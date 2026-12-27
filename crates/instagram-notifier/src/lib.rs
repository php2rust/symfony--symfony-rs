//! Port of symfony/instagram-notifier: the Instagram chat transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod instagram_options;
pub mod instagram_transport;
pub mod instagram_transport_factory;

pub use instagram_options::InstagramOptions;
pub use instagram_transport::InstagramTransport;
pub use instagram_transport_factory::InstagramTransportFactory;
