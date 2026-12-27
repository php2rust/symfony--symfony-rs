//! Port of symfony/twitter-notifier: the `Twitter` chat transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod twitter_options;
pub mod twitter_transport;
pub mod twitter_transport_factory;

pub use twitter_options::{MediaAttachment, TwitterOptions};
pub use twitter_transport::TwitterTransport;
pub use twitter_transport_factory::TwitterTransportFactory;
