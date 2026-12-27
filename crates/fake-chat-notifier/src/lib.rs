//! Port of symfony/fake-chat-notifier: the `FakeChat` e-mail and logger
//! transports.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod fake_chat_email_transport;
pub mod fake_chat_logger_transport;
pub mod fake_chat_transport_factory;

pub use fake_chat_email_transport::FakeChatEmailTransport;
pub use fake_chat_logger_transport::FakeChatLoggerTransport;
pub use fake_chat_transport_factory::FakeChatTransportFactory;
