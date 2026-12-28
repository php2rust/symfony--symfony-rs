//! Port of symfony/notifier Message/ChatMessage.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Message/ChatMessage.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject};

use super::{Field, MessageInterface, SharedOptions, text};
use crate::notification::{Notification, SharedNotification};

/// `class ChatMessage implements MessageInterface, FromNotificationInterface`.
#[derive(Debug)]
pub struct ChatMessage {
    subject: Field<String>,
    options: Field<Option<SharedOptions>>,
    transport: Field<Option<String>>,
    notification: Field<Option<SharedNotification>>,
}

impl ChatMessage {
    /// `ChatMessage::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Message\\ChatMessage";

    /// `new ChatMessage($subject, $options)`.
    pub fn new(subject: &str, options: Option<SharedOptions>) -> Self {
        Self {
            subject: Field::new(subject.to_owned()),
            options: Field::new(options),
            transport: Field::new(None),
            notification: Field::new(None),
        }
    }

    /// `ChatMessage::fromNotification($notification)`.
    pub fn from_notification(notification: &SharedNotification) -> Self {
        let message = Self::new(&notification.get_subject(), None);
        message.notification.set(Some(Arc::clone(notification)));
        message
    }

    /// `subject($subject)`.
    pub fn set_subject(&self, subject: &str) -> &Self {
        self.subject.set(subject.to_owned());
        self
    }

    /// `options($options)`.
    pub fn set_options(&self, options: SharedOptions) -> &Self {
        self.options.set(Some(options));
        self
    }

    /// `transport($transport)`.
    pub fn set_transport(&self, transport: Option<&str>) -> &Self {
        self.transport.set(transport.map(str::to_owned));
        self
    }

    /// `getNotification()`.
    pub fn get_notification(&self) -> Option<Arc<Notification>> {
        self.notification.get()
    }
}

impl MessageInterface for ChatMessage {
    fn recipient_id(&self) -> Option<String> {
        self.options.get().and_then(|o| o.recipient_id())
    }

    fn subject(&self) -> String {
        self.subject.get()
    }

    fn options(&self) -> Option<SharedOptions> {
        self.options.get()
    }

    fn transport(&self) -> Option<String> {
        self.transport.get()
    }

    fn notification(&self) -> Option<Option<SharedNotification>> {
        Some(self.notification.get())
    }
}

impl PhpObject for ChatMessage {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            "subject",
            php2rs_compatibility_tools::value::Value::from(self.subject.get()),
        );
        properties.insert("transport", text(self.transport.get()));
        properties
    }
}
