//! The `Messenger` namespace (feature `messenger`): the message the mailer
//! sends through a message bus, and its handler.
//!
//! Upstream: none

pub mod message_handler;
pub mod send_email_message;
pub mod throwable;

pub use message_handler::MessageHandler;
pub use send_email_message::SendEmailMessage;
pub use throwable::MailerThrowable;
