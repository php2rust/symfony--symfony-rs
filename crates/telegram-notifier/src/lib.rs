//! Port of symfony/telegram-notifier: the `Telegram` chat transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod reply;
pub mod telegram_options;
pub mod telegram_transport;
pub mod telegram_transport_factory;

pub use telegram_options::TelegramOptions;
pub use telegram_transport::TelegramTransport;
pub use telegram_transport_factory::TelegramTransportFactory;
