//! Port of Symfony\Component\Notifier\Bridge\Mobyt\MobytOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mobyt-notifier MobytOptions.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::notification::{
    IMPORTANCE_HIGH, IMPORTANCE_LOW, IMPORTANCE_MEDIUM, IMPORTANCE_URGENT, Notification,
};
use symfony_notifier::transport::http_support::text;
use symfony_notifier::{Error, Result};

/// `final class MobytOptions implements MessageOptionsInterface`.
#[derive(Debug, Clone, Default)]
pub struct MobytOptions {
    options: PhpArray,
}

impl MobytOptions {
    /// `MobytOptions::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Mobyt\\MobytOptions";

    /// `MobytOptions::MESSAGE_TYPE_QUALITY_HIGH`.
    pub const MESSAGE_TYPE_QUALITY_HIGH: &'static str = "N";
    /// `MobytOptions::MESSAGE_TYPE_QUALITY_MEDIUM`.
    pub const MESSAGE_TYPE_QUALITY_MEDIUM: &'static str = "L";
    /// `MobytOptions::MESSAGE_TYPE_QUALITY_LOW`.
    pub const MESSAGE_TYPE_QUALITY_LOW: &'static str = "LL";

    /// `new MobytOptions($options)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when `message_type` is not supported.
    pub fn new(options: PhpArray) -> Result<Self> {
        if let Some(message_type) = options.get(&Key::from("message_type"))
            && !message_type.is_null()
        {
            Self::validate_message_type(&text(message_type))?;
        }

        Ok(Self { options })
    }

    /// `MobytOptions::fromNotification($notification)`.
    #[must_use]
    pub fn from_notification(notification: &Notification) -> Self {
        #[expect(
            clippy::match_same_arms,
            reason = "upstream's match lists HIGH and URGENT apart from the default"
        )]
        let message_type = match notification.get_importance().as_str() {
            IMPORTANCE_HIGH | IMPORTANCE_URGENT => Self::MESSAGE_TYPE_QUALITY_HIGH,
            IMPORTANCE_MEDIUM => Self::MESSAGE_TYPE_QUALITY_MEDIUM,
            IMPORTANCE_LOW => Self::MESSAGE_TYPE_QUALITY_LOW,
            _ => Self::MESSAGE_TYPE_QUALITY_HIGH,
        };
        let mut options = Self::default();
        options
            .options
            .insert("message_type", Value::from(message_type));

        options
    }

    /// `messageType($type)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the type is not supported.
    pub fn message_type(mut self, message_type: &str) -> Result<Self> {
        Self::validate_message_type(message_type)?;
        self.options
            .insert("message_type", Value::from(message_type));

        Ok(self)
    }

    /// `MobytOptions::validateMessageType($type)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the type is not supported.
    pub fn validate_message_type(message_type: &str) -> Result<String> {
        let supported = [
            Self::MESSAGE_TYPE_QUALITY_HIGH,
            Self::MESSAGE_TYPE_QUALITY_MEDIUM,
            Self::MESSAGE_TYPE_QUALITY_LOW,
        ];
        if !supported.contains(&message_type) {
            return Err(Error::invalid_argument(format!(
                "The message type \"{message_type}\" is not supported; supported message types are: \"{}\"",
                supported.join("\", \"")
            )));
        }

        Ok(message_type.to_owned())
    }
}

impl MessageOptionsInterface for MobytOptions {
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
