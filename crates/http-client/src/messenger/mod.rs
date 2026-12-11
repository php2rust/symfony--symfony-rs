//! The messages and handlers of `Symfony\Component\HttpClient\Messenger`:
//! plain classes that symfony/messenger can dispatch, with no dependency
//! on it.
//!
//! Upstream: none

pub mod ping_webhook_message;
pub mod ping_webhook_message_handler;

pub use ping_webhook_message::PingWebhookMessage;
pub use ping_webhook_message_handler::PingWebhookMessageHandler;
