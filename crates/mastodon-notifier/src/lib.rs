//! Port of symfony/mastodon-notifier: the `Mastodon` chat transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod mastodon_options;
pub mod mastodon_transport;
pub mod mastodon_transport_factory;

pub use mastodon_options::{MastodonOptions, MediaAttachment};
pub use mastodon_transport::MastodonTransport;
pub use mastodon_transport_factory::MastodonTransportFactory;
