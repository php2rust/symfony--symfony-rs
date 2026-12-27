//! Port of symfony/rocket-chat-notifier: the `RocketChat` chat transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod rocket_chat_options;
pub mod rocket_chat_transport;
pub mod rocket_chat_transport_factory;

pub use rocket_chat_options::RocketChatOptions;
pub use rocket_chat_transport::RocketChatTransport;
pub use rocket_chat_transport_factory::RocketChatTransportFactory;
