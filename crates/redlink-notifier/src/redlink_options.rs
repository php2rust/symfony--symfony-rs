//! Port of Symfony\Component\Notifier\Bridge\Redlink\RedlinkOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/redlink-notifier RedlinkOptions.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::transport::http_support::{array_filter, text};

/// `final class RedlinkOptions implements MessageOptionsInterface`.
#[derive(Debug, Clone, Default)]
pub struct RedlinkOptions {
    options: PhpArray,
}

impl RedlinkOptions {
    /// `RedlinkOptions::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Redlink\\RedlinkOptions";

    /// `new RedlinkOptions($options)`.
    #[must_use]
    pub fn new(options: PhpArray) -> Self {
        Self { options }
    }

    /// `validity($validity)`.
    #[must_use]
    pub fn validity(self, validity: i64) -> Self {
        self.set("validity", Value::Int(validity))
    }

    /// `scheduleTime($scheduleTime)`.
    #[must_use]
    pub fn schedule_time(self, schedule_time: i64) -> Self {
        self.set("scheduleTime", Value::Int(schedule_time))
    }

    /// `type($type)`.
    #[must_use]
    pub fn r#type(self, r#type: i64) -> Self {
        self.set("type", Value::Int(r#type))
    }

    /// `shortLink($shortLink)`.
    #[must_use]
    pub fn short_link(self, short_link: bool) -> Self {
        self.set("shortLink", Value::Bool(short_link))
    }

    /// `webhookUrl($webhookUrl)`.
    #[must_use]
    pub fn webhook_url(self, webhook_url: &str) -> Self {
        self.set("webhookUrl", Value::from(webhook_url))
    }

    /// `externalId($externalId)`.
    #[must_use]
    pub fn external_id(self, external_id: &str) -> Self {
        self.set("externalId", Value::from(external_id))
    }

    fn set(mut self, key: &str, value: Value) -> Self {
        self.options.insert(key, value);
        self
    }
}

impl MessageOptionsInterface for RedlinkOptions {
    /// `toArray()`: `array_filter($this->options)`.
    fn to_array(&self) -> PhpArray {
        array_filter(&self.options)
    }

    fn recipient_id(&self) -> Option<String> {
        match self.options.get(&Key::from("externalId")) {
            None | Some(Value::Null) => None,
            Some(id) => Some(text(id)),
        }
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
