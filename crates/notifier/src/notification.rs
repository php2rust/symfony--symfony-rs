//! Port of symfony/notifier Notification/Notification.php and the
//! Notification interfaces (`ChatNotificationInterface`, ...).
//!
//! A notification is a shared PHP object: [`SharedNotification`]. A
//! subclass that implements one of the `*NotificationInterface`s gives
//! its methods with [`NotificationHooks`] (and its class name).
//!
//! `exception()` keeps the throwable's class and message; its text
//! (`getExceptionAsString()`) has no PHP stack trace, as the
//! error-handler port has none.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Notification/Notification.php Notification/ChatNotificationInterface.php Notification/DesktopNotificationInterface.php Notification/EmailNotificationInterface.php Notification/PushNotificationInterface.php Notification/SmsNotificationInterface.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::Result;
use crate::message::SharedMessage;
use crate::recipient::RecipientInterface;

/// `Notification::IMPORTANCE_URGENT`.
pub const IMPORTANCE_URGENT: &str = "urgent";
/// `Notification::IMPORTANCE_HIGH`.
pub const IMPORTANCE_HIGH: &str = "high";
/// `Notification::IMPORTANCE_MEDIUM`.
pub const IMPORTANCE_MEDIUM: &str = "medium";
/// `Notification::IMPORTANCE_LOW`.
pub const IMPORTANCE_LOW: &str = "low";

/// A shared notification.
pub type SharedNotification = Arc<Notification>;

/// The methods of a `Notification` subclass: the `*NotificationInterface`
/// methods it implements (`None`: the subclass does not implement that
/// interface), and `getChannels()` when it overrides it.
pub trait NotificationHooks: Send + Sync {
    /// `$notification::class`.
    fn class(&self) -> &str;

    /// `getChannels($recipient)` when the subclass overrides it.
    fn channels(
        &self,
        _notification: &Notification,
        _recipient: &dyn RecipientInterface,
    ) -> Option<Vec<String>> {
        None
    }

    /// `asChatMessage($recipient, $transport)` of a
    /// `ChatNotificationInterface`.
    fn as_chat_message(
        &self,
        _notification: &SharedNotification,
        _recipient: &dyn RecipientInterface,
        _transport: Option<&str>,
    ) -> Option<Result<Option<SharedMessage>>> {
        None
    }

    /// `asSmsMessage($recipient, $transport)` of a
    /// `SmsNotificationInterface`.
    fn as_sms_message(
        &self,
        _notification: &SharedNotification,
        _recipient: &dyn RecipientInterface,
        _transport: Option<&str>,
    ) -> Option<Result<Option<SharedMessage>>> {
        None
    }

    /// `asPushMessage($recipient, $transport)` of a
    /// `PushNotificationInterface`.
    fn as_push_message(
        &self,
        _notification: &SharedNotification,
        _recipient: &dyn RecipientInterface,
        _transport: Option<&str>,
    ) -> Option<Result<Option<SharedMessage>>> {
        None
    }

    /// `asDesktopMessage($recipient, $transport)` of a
    /// `DesktopNotificationInterface`.
    fn as_desktop_message(
        &self,
        _notification: &SharedNotification,
        _recipient: &dyn RecipientInterface,
        _transport: Option<&str>,
    ) -> Option<Result<Option<SharedMessage>>> {
        None
    }

    /// `asEmailMessage($recipient, $transport)` of an
    /// `EmailNotificationInterface`.
    #[cfg(feature = "mailer")]
    fn as_email_message(
        &self,
        _notification: &SharedNotification,
        _recipient: &dyn RecipientInterface,
        _transport: Option<&str>,
    ) -> Option<Result<Option<crate::message::email_message::EmailMessage>>> {
        None
    }
}

/// The throwable a notification was made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationException {
    /// `$exception::class`.
    pub class: String,
    /// `getMessage()`.
    pub message: String,
}

#[derive(Debug, Clone)]
struct State {
    channels: Vec<String>,
    subject: String,
    content: String,
    emoji: String,
    exception: Option<NotificationException>,
    exception_as_string: String,
    importance: String,
}

/// `class Notification`.
pub struct Notification {
    state: Mutex<State>,
    hooks: Option<Arc<dyn NotificationHooks>>,
}

impl fmt::Debug for Notification {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Notification")
            .field("class", &self.class())
            .field("state", &*self.state())
            .finish()
    }
}

impl Notification {
    /// `Notification::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Notification\\Notification";

    /// `new Notification($subject, $channels)`.
    pub fn new(subject: &str, channels: &[&str]) -> Self {
        Self {
            state: Mutex::new(State {
                channels: channels.iter().map(|c| (*c).to_owned()).collect(),
                subject: subject.to_owned(),
                content: String::new(),
                emoji: String::new(),
                exception: None,
                exception_as_string: String::new(),
                importance: IMPORTANCE_HIGH.to_owned(),
            }),
            hooks: None,
        }
    }

    /// `new Notification(...)` of a shared notification.
    pub fn shared(subject: &str, channels: &[&str]) -> SharedNotification {
        Arc::new(Self::new(subject, channels))
    }

    /// The notification as an instance of a subclass with `hooks`.
    #[must_use]
    pub fn with_hooks(mut self, hooks: Arc<dyn NotificationHooks>) -> Self {
        self.hooks = Some(hooks);
        self
    }

    /// The subclass's methods, if any.
    pub fn hooks(&self) -> Option<&Arc<dyn NotificationHooks>> {
        self.hooks.as_ref()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$notification::class`.
    pub fn class(&self) -> &str {
        self.hooks.as_ref().map_or(Self::CLASS, |h| h.class())
    }

    /// `Notification::fromThrowable($exception, $channels)`.
    pub fn from_throwable(exception: NotificationException, channels: &[&str]) -> Self {
        let notification = Self::new("", channels);
        notification.exception(exception);
        notification
    }

    /// `subject($subject)`.
    pub fn subject(&self, subject: &str) -> &Self {
        subject.clone_into(&mut self.state().subject);
        self
    }

    /// `getSubject()`.
    pub fn get_subject(&self) -> String {
        self.state().subject.clone()
    }

    /// `content($content)`.
    pub fn content(&self, content: &str) -> &Self {
        content.clone_into(&mut self.state().content);
        self
    }

    /// `getContent()`.
    pub fn get_content(&self) -> String {
        self.state().content.clone()
    }

    /// `importance($importance)`.
    pub fn importance(&self, importance: &str) -> &Self {
        importance.clone_into(&mut self.state().importance);
        self
    }

    /// `getImportance()`.
    pub fn get_importance(&self) -> String {
        self.state().importance.clone()
    }

    /// `importanceFromLogLevelName($level)`. An unknown level gives `low`
    /// (PHP reads an undefined array key, a warning, then compares
    /// `null`).
    pub fn importance_from_log_level_name(&self, level: &str) -> &Self {
        let level = match level.to_ascii_lowercase().as_str() {
            "debug" => 100,
            "info" => 200,
            "notice" => 250,
            "warning" => 300,
            "error" => 400,
            "critical" => 500,
            "alert" => 550,
            "emergency" => 600,
            _ => 0,
        };
        let importance = if level >= 500 {
            IMPORTANCE_URGENT
        } else if level >= 400 {
            IMPORTANCE_HIGH
        } else {
            IMPORTANCE_LOW
        };
        self.importance(importance)
    }

    /// `emoji($emoji)`.
    pub fn emoji(&self, emoji: &str) -> &Self {
        emoji.clone_into(&mut self.state().emoji);
        self
    }

    /// `getEmoji()`.
    pub fn get_emoji(&self) -> String {
        let state = self.state();
        if !state.emoji.is_empty() {
            return state.emoji.clone();
        }
        Self::default_emoji(&state)
    }

    /// `getDefaultEmoji()`.
    fn default_emoji(state: &State) -> String {
        if state.exception_as_string.is_empty() {
            return String::new();
        }
        match state.importance.as_str() {
            IMPORTANCE_URGENT => "🌩️",
            IMPORTANCE_HIGH => "🌧️",
            IMPORTANCE_MEDIUM => "🌦️",
            _ => "⛅",
        }
        .to_owned()
    }

    /// `exception($exception)`: the subject is the short class name and
    /// the message.
    pub fn exception(&self, exception: NotificationException) -> &Self {
        let short = exception
            .class
            .rsplit('\\')
            .next()
            .unwrap_or_default()
            .to_owned();
        let mut state = self.state();
        state.subject = format!("{short}: {}", exception.message);
        state.exception_as_string = if exception.message.is_empty() {
            exception.class.clone()
        } else {
            format!("{}: {}", exception.class, exception.message)
        };
        state.exception = Some(exception);
        drop(state);
        self
    }

    /// `getException()`.
    pub fn get_exception(&self) -> Option<NotificationException> {
        self.state().exception.clone()
    }

    /// `getExceptionAsString()`.
    pub fn get_exception_as_string(&self) -> String {
        self.state().exception_as_string.clone()
    }

    /// `channels($channels)`.
    pub fn channels(&self, channels: &[&str]) -> &Self {
        self.state().channels = channels.iter().map(|c| (*c).to_owned()).collect();
        self
    }

    /// `getChannels($recipient)`.
    pub fn get_channels(&self, recipient: &dyn RecipientInterface) -> Vec<String> {
        if let Some(channels) = self
            .hooks
            .as_ref()
            .and_then(|h| h.channels(self, recipient))
        {
            return channels;
        }
        self.state().channels.clone()
    }
}
