//! Port of symfony/message-media-notifier: the `MessageMedia` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod message_media_options;
pub mod message_media_transport;
pub mod message_media_transport_factory;

pub use message_media_options::MessageMediaOptions;
pub use message_media_transport::MessageMediaTransport;
pub use message_media_transport_factory::MessageMediaTransportFactory;
