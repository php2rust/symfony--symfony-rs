//! Port of Symfony\Component\Notifier\Bridge\Ntfy\NtfyOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ntfy-notifier NtfyOptions.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_clock::{Clock, SharedClock};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::notification::{
    IMPORTANCE_HIGH, IMPORTANCE_LOW, IMPORTANCE_URGENT, Notification,
};
use symfony_notifier::{Error, Result};

/// `final class NtfyOptions implements MessageOptionsInterface`.
#[derive(Debug, Clone)]
pub struct NtfyOptions {
    options: PhpArray,
    clock: SharedClock,
}

impl Default for NtfyOptions {
    fn default() -> Self {
        Self::new(PhpArray::new(), None)
    }
}

impl NtfyOptions {
    /// `NtfyOptions::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Ntfy\\NtfyOptions";

    /// `NtfyOptions::PRIORITY_URGENT`.
    pub const PRIORITY_URGENT: i64 = 5;
    /// `NtfyOptions::PRIORITY_HIGH`.
    pub const PRIORITY_HIGH: i64 = 4;
    /// `NtfyOptions::PRIORITY_DEFAULT`.
    pub const PRIORITY_DEFAULT: i64 = 3;
    /// `NtfyOptions::PRIORITY_LOW`.
    pub const PRIORITY_LOW: i64 = 2;
    /// `NtfyOptions::PRIORITY_MIN`.
    pub const PRIORITY_MIN: i64 = 1;

    /// `new NtfyOptions($options, $clock)`; the clock is `Clock::get()`
    /// when none is given.
    #[must_use]
    pub fn new(options: PhpArray, clock: Option<SharedClock>) -> Self {
        Self {
            options,
            clock: clock.unwrap_or_else(Clock::get),
        }
    }

    /// `NtfyOptions::fromNotification($notification)`.
    #[must_use]
    pub fn from_notification(notification: &Notification) -> Self {
        Self::default()
            .set_title(&notification.get_subject())
            .set_message(&notification.get_content())
            .set_string_priority(&notification.get_importance())
            .add_tag(&notification.get_emoji())
    }

    /// `setMessage($message)`.
    #[must_use]
    pub fn set_message(mut self, message: &str) -> Self {
        self.options.insert("message", Value::from(message));
        self
    }

    /// `setTitle($title)`.
    #[must_use]
    pub fn set_title(mut self, title: &str) -> Self {
        self.options.insert("title", Value::from(title));
        self
    }

    /// `setStringPriority($priority)`: a notification importance.
    #[must_use]
    pub fn set_string_priority(self, priority: &str) -> Self {
        match priority {
            IMPORTANCE_URGENT => self.set_priority(Self::PRIORITY_URGENT),
            IMPORTANCE_HIGH => self.set_priority(Self::PRIORITY_HIGH),
            IMPORTANCE_LOW => self.set_priority(Self::PRIORITY_LOW),
            _ => self.set_priority(Self::PRIORITY_DEFAULT),
        }
    }

    /// `setPriority($priority)`: other values are ignored.
    #[must_use]
    pub fn set_priority(mut self, priority: i64) -> Self {
        if (Self::PRIORITY_MIN..=Self::PRIORITY_URGENT).contains(&priority) {
            self.options.insert("priority", Value::Int(priority));
        }
        self
    }

    /// `addTag($tag)`.
    #[must_use]
    pub fn add_tag(self, tag: &str) -> Self {
        self.append("tags", Value::from(tag))
    }

    /// `setTags($tags)`.
    #[must_use]
    pub fn set_tags(mut self, tags: PhpArray) -> Self {
        self.options.insert("tags", Value::Array(tags));
        self
    }

    /// `setDelay($dateTime)`.
    ///
    /// # Errors
    ///
    /// `LogicException` when the date is not in the future.
    pub fn set_delay(mut self, date_time: &DateTimeImmutable) -> Result<Self> {
        if *date_time > self.clock.now() {
            self.options
                .insert("delay", Value::from(date_time.get_timestamp().to_string()));
        } else {
            return Err(Error::logic("Delayed date must be defined in the future."));
        }

        Ok(self)
    }

    /// `setActions($actions)`.
    #[must_use]
    pub fn set_actions(mut self, actions: PhpArray) -> Self {
        self.options.insert("actions", Value::Array(actions));
        self
    }

    /// `addAction($action)`.
    #[must_use]
    pub fn add_action(self, action: PhpArray) -> Self {
        self.append("actions", Value::Array(action))
    }

    /// `setClick($url)`.
    #[must_use]
    pub fn set_click(mut self, url: &str) -> Self {
        self.options.insert("click", Value::from(url));
        self
    }

    /// `setAttachment($attachment)`.
    #[must_use]
    pub fn set_attachment(mut self, attachment: &str) -> Self {
        self.options.insert("attach", Value::from(attachment));
        self
    }

    /// `setFilename($filename)`.
    #[must_use]
    pub fn set_filename(mut self, filename: &str) -> Self {
        self.options.insert("filename", Value::from(filename));
        self
    }

    /// `setEmail($email)`.
    #[must_use]
    pub fn set_email(mut self, email: &str) -> Self {
        self.options.insert("email", Value::from(email));
        self
    }

    /// `setCache($enable)`.
    #[must_use]
    pub fn set_cache(self, enable: bool) -> Self {
        self.switch("cache", enable)
    }

    /// `setFirebase($enable)`.
    #[must_use]
    pub fn set_firebase(self, enable: bool) -> Self {
        self.switch("firebase", enable)
    }

    /// `$this->options[$key][] = $value`.
    fn append(mut self, key: &str, value: Value) -> Self {
        let mut list = match self.options.get(&Key::from(key)) {
            Some(Value::Array(list)) => list.clone(),
            _ => PhpArray::new(),
        };
        // A list of options has a free next index.
        let _ = list.push(value);
        self.options.insert(key, Value::Array(list));
        self
    }

    /// `'no'` when disabled; unset when enabled.
    fn switch(mut self, key: &str, enable: bool) -> Self {
        if enable {
            self.options.remove(&Key::from(key));
        } else {
            self.options.insert(key, Value::from("no"));
        }
        self
    }
}

impl MessageOptionsInterface for NtfyOptions {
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
