//! Port of symfony/zulip-notifier: the `Zulip` chat transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod zulip_options;
pub mod zulip_transport;
pub mod zulip_transport_factory;

pub use zulip_options::ZulipOptions;
pub use zulip_transport::ZulipTransport;
pub use zulip_transport_factory::ZulipTransportFactory;
