//! Port of symfony/zendesk-notifier: the `Zendesk` chat transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod zendesk_options;
pub mod zendesk_transport;
pub mod zendesk_transport_factory;

pub use zendesk_options::ZendeskOptions;
pub use zendesk_transport::ZendeskTransport;
pub use zendesk_transport_factory::ZendeskTransportFactory;
