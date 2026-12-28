//! Port of Symfony\Component\Notifier\Bridge\OneSignal\OneSignalOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/one-signal-notifier OneSignalOptions.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::notification::Notification;
use symfony_notifier::transport::http_support::text;

/// `final class OneSignalOptions implements MessageOptionsInterface`.
#[derive(Debug, Clone, Default)]
pub struct OneSignalOptions {
    options: PhpArray,
}

impl OneSignalOptions {
    /// `OneSignalOptions::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\OneSignal\\OneSignalOptions";

    /// `new OneSignalOptions($options)`.
    #[must_use]
    pub fn new(options: PhpArray) -> Self {
        Self { options }
    }

    /// `OneSignalOptions::fromNotification($notification)`.
    #[must_use]
    pub fn from_notification(notification: &Notification) -> Self {
        Self::default()
            .headings(PhpArray::from_iter([(
                "en",
                Value::from(notification.get_subject()),
            )]))
            .contents(PhpArray::from_iter([(
                "en",
                Value::from(notification.get_content()),
            )]))
    }

    /// `headings($headings)`.
    #[must_use]
    pub fn headings(self, headings: PhpArray) -> Self {
        self.set("headings", Value::Array(headings))
    }

    /// `contents($contents)`.
    #[must_use]
    pub fn contents(self, contents: PhpArray) -> Self {
        self.set("contents", Value::Array(contents))
    }

    /// `url($url)`.
    #[must_use]
    pub fn url(self, url: &str) -> Self {
        self.set("url", Value::from(url))
    }

    /// `data($data)`.
    #[must_use]
    pub fn data(self, data: PhpArray) -> Self {
        self.set("data", Value::Array(data))
    }

    /// `sendAfter($datetime)`: formatted as `Y-m-d H:i:sO`.
    #[must_use]
    pub fn send_after(self, datetime: &DateTimeImmutable) -> Self {
        self.set("send_after", Value::from(datetime.format("Y-m-d H:i:sO")))
    }

    /// `externalId($externalId)`.
    #[must_use]
    pub fn external_id(self, external_id: &str) -> Self {
        self.set("external_id", Value::from(external_id))
    }

    /// `recipient($id)`.
    #[must_use]
    pub fn recipient(self, id: &str) -> Self {
        self.set("recipient_id", Value::from(id))
    }

    /// `isExternalUserId($flag = true)`.
    #[expect(
        clippy::wrong_self_convention,
        reason = "upstream's builder method name"
    )]
    #[must_use]
    pub fn is_external_user_id(self, flag: bool) -> Self {
        self.set("is_external_user_id", Value::Bool(flag))
    }

    fn set(mut self, key: &str, value: Value) -> Self {
        self.options.insert(key, value);
        self
    }
}

impl MessageOptionsInterface for OneSignalOptions {
    /// `toArray()`: the options without `recipient_id`.
    fn to_array(&self) -> PhpArray {
        let mut options = self.options.clone();
        options.remove(&Key::from("recipient_id"));
        options
    }

    fn recipient_id(&self) -> Option<String> {
        match self.options.get(&Key::from("recipient_id")) {
            None | Some(Value::Null) => None,
            Some(id) => Some(text(id)),
        }
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
