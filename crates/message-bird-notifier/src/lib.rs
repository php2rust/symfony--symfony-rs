//! Port of symfony/message-bird-notifier: the `MessageBird` SMS transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod message_bird_options;
pub mod message_bird_transport;
pub mod message_bird_transport_factory;

pub use message_bird_options::MessageBirdOptions;
pub use message_bird_transport::MessageBirdTransport;
pub use message_bird_transport_factory::MessageBirdTransportFactory;
