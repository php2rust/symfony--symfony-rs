//! Shorthands for the messages the bridges' tests make
//! (`new SmsMessage(...)`, `new ChatMessage(...)`, ...), as shared
//! messages.
//!
//! Upstream: none

#![expect(
    clippy::missing_panics_doc,
    clippy::expect_used,
    reason = "test helpers: a bad message is a test bug"
)]

use std::sync::Arc;

use crate::message::{
    ChatMessage, DesktopMessage, MessageOptionsInterface, PushMessage, SharedMessage,
    SharedOptions, SmsMessage,
};

/// The options as shared options.
#[must_use]
pub fn options(options: impl MessageOptionsInterface) -> SharedOptions {
    Arc::new(options)
}

/// `new SmsMessage($phone, $subject)`.
#[must_use]
pub fn sms(phone: &str, subject: &str) -> SharedMessage {
    sms_with(phone, subject, "", None)
}

/// `new SmsMessage($phone, $subject, $from, $options)`.
#[must_use]
pub fn sms_with(
    phone: &str,
    subject: &str,
    from: &str,
    options: Option<SharedOptions>,
) -> SharedMessage {
    Arc::new(SmsMessage::new(phone, subject, from, options).expect("a phone number"))
}

/// `new ChatMessage($subject)`.
#[must_use]
pub fn chat(subject: &str) -> SharedMessage {
    Arc::new(ChatMessage::new(subject, None))
}

/// `new ChatMessage($subject, $options)`.
#[must_use]
pub fn chat_with(subject: &str, options: SharedOptions) -> SharedMessage {
    Arc::new(ChatMessage::new(subject, Some(options)))
}

/// `new PushMessage($subject, $content, $options)`.
#[must_use]
pub fn push(subject: &str, content: &str, options: Option<SharedOptions>) -> SharedMessage {
    Arc::new(PushMessage::new(subject, content, options))
}

/// `new DesktopMessage($subject, $content, $options)`.
#[must_use]
pub fn desktop(subject: &str, content: &str, options: Option<SharedOptions>) -> SharedMessage {
    Arc::new(DesktopMessage::new(subject, content, options))
}

/// `new DummyMessage()`.
#[must_use]
pub fn dummy() -> SharedMessage {
    super::DummyMessage::shared()
}
