//! Port of symfony/discord-notifier: the Discord webhook and bot chat
//! transports.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod discord_bot_transport;
pub mod discord_options;
pub mod discord_transport;
pub mod discord_transport_factory;
pub mod embeds;
mod errors;

pub use discord_bot_transport::DiscordBotTransport;
pub use discord_options::DiscordOptions;
pub use discord_transport::DiscordTransport;
pub use discord_transport_factory::DiscordTransportFactory;
