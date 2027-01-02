//! Port of Symfony\Component\Notifier\Bridge\Pushover\PushoverOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/pushover-notifier PushoverOptions.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::notification::{
    IMPORTANCE_HIGH, IMPORTANCE_LOW, IMPORTANCE_MEDIUM, IMPORTANCE_URGENT, Notification,
};
use symfony_notifier::transport::http_support::text;
use symfony_notifier::{Error, Result};

/// `PushoverOptions::PRIORITIES`.
const PRIORITIES: [i64; 5] = [-2, -1, 0, 1, 2];

/// `PushoverOptions::SOUNDS`.
const SOUNDS: [&str; 23] = [
    "pushover",
    "bike",
    "bugle",
    "cashregister",
    "classical",
    "cosmic",
    "falling",
    "gamelan",
    "incoming",
    "intermission",
    "magic",
    "mechanical",
    "pianobar",
    "siren",
    "spacealarm",
    "tugboat",
    "alien",
    "climb",
    "persistent",
    "echo",
    "updown",
    "vibrate",
    "none",
];

/// `final class PushoverOptions implements MessageOptionsInterface`.
#[derive(Debug, Clone, Default)]
pub struct PushoverOptions {
    options: PhpArray,
}

impl PushoverOptions {
    /// `PushoverOptions::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Pushover\\PushoverOptions";

    /// `new PushoverOptions($options)`.
    #[must_use]
    pub fn new(options: PhpArray) -> Self {
        Self { options }
    }

    /// `PushoverOptions::fromNotification($notification)`.
    ///
    /// # Errors
    ///
    /// PHP's `UnhandledMatchError` for an importance that is not one of
    /// the four.
    pub fn from_notification(notification: &Notification) -> Result<Self> {
        let options = Self::default().title(&notification.get_subject());
        let importance = notification.get_importance();
        let priority = match importance.as_str() {
            IMPORTANCE_URGENT => 2,
            IMPORTANCE_HIGH => 1,
            IMPORTANCE_MEDIUM => 0,
            IMPORTANCE_LOW => -1,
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

        options.priority(priority)
    }

    /// `device($device)`.
    #[must_use]
    pub fn device(self, device: &str) -> Self {
        self.set("device", Value::from(device))
    }

    /// `asHtml($bool)`: `html` is `0` or `1`.
    #[expect(
        clippy::wrong_self_convention,
        reason = "upstream's builder method name"
    )]
    #[must_use]
    pub fn as_html(self, html: bool) -> Self {
        self.set("html", Value::Int(i64::from(html)))
    }

    /// `priority($priority)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a priority outside -2 to 2.
    pub fn priority(self, priority: i64) -> Result<Self> {
        if !PRIORITIES.contains(&priority) {
            let priorities = PRIORITIES.map(|priority| priority.to_string()).join(", ");
            return Err(Error::invalid_argument(format!(
                "Pushover notification priority must be one of \"{priorities}\"."
            )));
        }

        Ok(self.set("priority", Value::Int(priority)))
    }

    /// `expire($seconds)`.
    #[must_use]
    pub fn expire(self, seconds: i64) -> Self {
        self.set("expire", Value::Int(seconds))
    }

    /// `retry($seconds)`.
    #[must_use]
    pub fn retry(self, seconds: i64) -> Self {
        self.set("retry", Value::Int(seconds))
    }

    /// `sound($sound)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a sound Pushover does not have.
    pub fn sound(self, sound: &str) -> Result<Self> {
        if !SOUNDS.contains(&sound) {
            return Err(Error::invalid_argument(format!(
                "Pushover notification sound must be one of \"{}\".",
                SOUNDS.join(", ")
            )));
        }

        Ok(self.set("sound", Value::from(sound)))
    }

    /// `timestamp($timestamp)`.
    #[must_use]
    pub fn timestamp(self, timestamp: i64) -> Self {
        self.set("timestamp", Value::Int(timestamp))
    }

    /// `title($title)`.
    #[must_use]
    pub fn title(self, title: &str) -> Self {
        self.set("title", Value::from(title))
    }

    /// `url($url)`.
    #[must_use]
    pub fn url(self, url: &str) -> Self {
        self.set("url", Value::from(url))
    }

    /// `urlTitle($urlTitle)`.
    #[must_use]
    pub fn url_title(self, url_title: &str) -> Self {
        self.set("url_title", Value::from(url_title))
    }

    fn set(mut self, key: &str, value: Value) -> Self {
        self.options.insert(key, value);
        self
    }
}

impl MessageOptionsInterface for PushoverOptions {
    /// `toArray()`: the options without `attachment`.
    fn to_array(&self) -> PhpArray {
        let mut options = self.options.clone();
        options.remove(&Key::from("attachment"));
        options
    }

    fn recipient_id(&self) -> Option<String> {
        match self.options.get(&Key::from("device")) {
            None | Some(Value::Null) => None,
            Some(device) => Some(text(device)),
        }
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
