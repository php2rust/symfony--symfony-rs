//! Port of Symfony\Component\Notifier\Bridge\Pushy\PushyOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/pushy-notifier PushyOptions.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_clock::{Clock, SharedClock};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::notification::{
    IMPORTANCE_HIGH, IMPORTANCE_LOW, IMPORTANCE_MEDIUM, IMPORTANCE_URGENT, Notification,
};
use symfony_notifier::{Error, Result};

use crate::InterruptionLevel;

/// `final class PushyOptions implements MessageOptionsInterface`.
#[derive(Clone, Default)]
pub struct PushyOptions {
    options: PhpArray,
    clock: Option<SharedClock>,
}

impl std::fmt::Debug for PushyOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PushyOptions")
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

impl PushyOptions {
    /// `PushyOptions::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Pushy\\PushyOptions";

    /// `new PushyOptions($options)`.
    #[must_use]
    pub fn new(options: PhpArray) -> Self {
        Self {
            options,
            clock: None,
        }
    }

    /// The `$clock` argument: the clock that the schedule time is compared
    /// with, in place of the global clock.
    #[must_use]
    pub fn with_clock(mut self, clock: SharedClock) -> Self {
        self.clock = Some(clock);
        self
    }

    /// `PushyOptions::fromNotification($notification)`.
    ///
    /// # Errors
    ///
    /// PHP's `UnhandledMatchError` for an importance that is not one of
    /// the four.
    pub fn from_notification(notification: &Notification) -> Result<Self> {
        let importance = notification.get_importance();
        let level = match importance.as_str() {
            IMPORTANCE_URGENT => InterruptionLevel::Critical,
            IMPORTANCE_HIGH => InterruptionLevel::TimeSensitive,
            IMPORTANCE_MEDIUM => InterruptionLevel::Active,
            IMPORTANCE_LOW => InterruptionLevel::Passive,
            _ => {
                let message = format!(
                    "Unhandled match case {}",
                    php2rs_compatibility_tools::value::json::encode(
                        &Value::from(importance.as_str()),
                        0,
                        512
                    )
                    .ok()
                    .and_then(|encoded| encoded.json)
                    .unwrap_or_default()
                );
                return Err(Error::from_throwable(Box::new(Thrown::new(
                    "UnhandledMatchError",
                    message,
                    0,
                ))));
            }
        };

        Ok(Self::default().interruption_level(level))
    }

    /// `to($to)`: a device token or a list of them.
    #[must_use]
    pub fn to(self, to: impl Into<Value>) -> Self {
        self.set("to", to.into())
    }

    /// `contentAvailable($bool)`.
    #[must_use]
    pub fn content_available(self, content_available: bool) -> Self {
        self.set("content_available", Value::Bool(content_available))
    }

    /// `mutableContent($bool)`.
    #[must_use]
    pub fn mutable_content(self, mutable_content: bool) -> Self {
        self.set("mutable_content", Value::Bool(mutable_content))
    }

    /// `ttl($seconds)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` above 365 days.
    pub fn ttl(self, seconds: i64) -> Result<Self> {
        if seconds > 86_400 * 365 {
            return Err(Error::invalid_argument(
                "Pushy notification time to live cannot exceed 365 days.",
            ));
        }

        Ok(self.set("time_to_live", Value::Int(seconds)))
    }

    /// `schedule($seconds)`: a Unix timestamp within a year.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a time that is a year or more away.
    pub fn schedule(self, seconds: i64) -> Result<Self> {
        let now = self
            .clock
            .as_ref()
            .map_or_else(|| Clock::get().now(), |clock| clock.now());
        let time = DateTimeImmutable::create_from_timestamp(seconds)
            .map_err(|error| Error::from_throwable(Box::new(error)))?;
        let in_a_year = now
            .modify("+1 year")
            .map_err(|error| Error::from_throwable(Box::new(error)))?;
        if time >= in_a_year {
            return Err(Error::invalid_argument(
                "Pushy notification schedule time cannot exceed 1 year.",
            ));
        }

        Ok(self.set("schedule", Value::Int(seconds)))
    }

    /// `collapseKey($collapseKey)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` above 32 bytes.
    pub fn collapse_key(self, collapse_key: &str) -> Result<Self> {
        if 32 < collapse_key.len() {
            return Err(Error::invalid_argument(
                "Pushy notification collapse key cannot be longer than 32 characters.",
            ));
        }

        Ok(self.set("collapse_key", Value::from(collapse_key)))
    }

    /// `body($body)`.
    #[must_use]
    pub fn body(self, body: &str) -> Self {
        self.notification("body", Value::from(body))
    }

    /// `badge($badge)`.
    #[must_use]
    pub fn badge(self, badge: i64) -> Self {
        self.notification("badge", Value::Int(badge))
    }

    /// `threadId($threadId)`.
    #[must_use]
    pub fn thread_id(self, thread_id: i64) -> Self {
        self.notification("thread_id", Value::Int(thread_id))
    }

    /// `interruptionLevel($interruptionLevel)`.
    #[must_use]
    pub fn interruption_level(self, interruption_level: InterruptionLevel) -> Self {
        self.notification(
            "interruption_level",
            Value::from(interruption_level.value()),
        )
    }

    fn set(mut self, key: &str, value: Value) -> Self {
        self.options.insert(key, value);
        self
    }

    /// `$this->options['notification'][$key] = $value`.
    fn notification(mut self, key: &str, value: Value) -> Self {
        let mut notification = match self.options.get(&Key::from("notification")) {
            Some(Value::Array(notification)) => notification.clone(),
            _ => PhpArray::new(),
        };
        notification.insert(key, value);
        self.options
            .insert("notification", Value::Array(notification));
        self
    }
}

impl MessageOptionsInterface for PushyOptions {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }

    fn recipient_id(&self) -> Option<String> {
        match self.options.get(&Key::from("to")) {
            Some(Value::String(to)) => Some(to.to_string_lossy().into_owned()),
            _ => None,
        }
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
