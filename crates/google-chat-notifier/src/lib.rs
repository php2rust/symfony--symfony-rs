//! Port of symfony/google-chat-notifier: the Google Chat transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod google_chat_options;
pub mod google_chat_transport;
pub mod google_chat_transport_factory;

pub use google_chat_options::GoogleChatOptions;
pub use google_chat_transport::GoogleChatTransport;
pub use google_chat_transport_factory::GoogleChatTransportFactory;
