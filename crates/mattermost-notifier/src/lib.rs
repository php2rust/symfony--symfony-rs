//! Port of symfony/mattermost-notifier: the `Mattermost` chat transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod mattermost_options;
pub mod mattermost_transport;
pub mod mattermost_transport_factory;

pub use mattermost_options::MattermostOptions;
pub use mattermost_transport::MattermostTransport;
pub use mattermost_transport_factory::MattermostTransportFactory;
