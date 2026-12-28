//! Port of Symfony\Component\Notifier\Bridge\GoogleChat\GoogleChatOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/google-chat-notifier GoogleChatOptions.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_notifier::message::{ChatMessage, MessageInterface, MessageOptionsInterface};
use symfony_notifier::notification::Notification;

/// `final class GoogleChatOptions implements MessageOptionsInterface`.
#[derive(Debug, Clone, Default)]
pub struct GoogleChatOptions {
    thread_key: Option<String>,
    options: PhpArray,
}

impl GoogleChatOptions {
    /// `GoogleChatOptions::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\GoogleChat\\GoogleChatOptions";

    /// `new GoogleChatOptions($options)`.
    #[must_use]
    pub fn new(options: PhpArray) -> Self {
        Self {
            thread_key: None,
            options,
        }
    }

    /// `GoogleChatOptions::fromNotification($notification)`.
    #[must_use]
    pub fn from_notification(notification: &Notification) -> Self {
        let mut text = format!(
            "{} *{}* ",
            notification.get_emoji(),
            notification.get_subject()
        );
        let content = notification.get_content();
        if Value::from(content.as_str()).is_truthy() {
            text.push_str("\r\n");
            text.push_str(&content);
        }
        let exception = notification.get_exception_as_string();
        if Value::from(exception.as_str()).is_truthy() {
            text.push_str("\r\n```");
            text.push_str(&exception);
            text.push_str("```");
        }

        Self::default().text(&text)
    }

    /// `GoogleChatOptions::fromMessage($message)`.
    #[must_use]
    pub fn from_message(message: &ChatMessage) -> Self {
        Self::default().text(&message.subject())
    }

    /// `cardV2($card)`: appends to `cardsV2`.
    #[must_use]
    pub fn card_v2(mut self, card: PhpArray) -> Self {
        let mut cards = match self.options.get(&Key::from("cardsV2")) {
            Some(Value::Array(cards)) => cards.clone(),
            _ => PhpArray::new(),
        };
        let _ = cards.push(Value::Array(card));
        self.options.insert("cardsV2", Value::Array(cards));
        self
    }

    /// `text($text)`.
    #[must_use]
    pub fn text(mut self, text: &str) -> Self {
        self.options.insert("text", Value::from(text));
        self
    }

    /// `setThreadKey($threadKey)`.
    #[must_use]
    pub fn set_thread_key(mut self, thread_key: Option<&str>) -> Self {
        self.thread_key = thread_key.map(str::to_owned);
        self
    }

    /// `getThreadKey()`.
    #[must_use]
    pub fn get_thread_key(&self) -> Option<&str> {
        self.thread_key.as_deref()
    }
}

impl MessageOptionsInterface for GoogleChatOptions {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }

    fn recipient_id(&self) -> Option<String> {
        None
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
