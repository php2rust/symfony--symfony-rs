//! Port of symfony/notifier Message/PushMessage.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Message/PushMessage.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject};

use super::{Field, MessageInterface, SharedOptions, text};
use crate::notification::SharedNotification;

/// `class PushMessage implements MessageInterface, FromNotificationInterface`.
#[derive(Debug)]
pub struct PushMessage {
    subject: Field<String>,
    content: Field<String>,
    options: Field<Option<SharedOptions>>,
    transport: Field<Option<String>>,
    notification: Field<Option<SharedNotification>>,
}

impl PushMessage {
    /// `PushMessage::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Message\\PushMessage";

    /// `new PushMessage($subject, $content, $options)`.
    pub fn new(subject: &str, content: &str, options: Option<SharedOptions>) -> Self {
        Self {
            subject: Field::new(subject.to_owned()),
            content: Field::new(content.to_owned()),
            options: Field::new(options),
            transport: Field::new(None),
            notification: Field::new(None),
        }
    }

    /// `PushMessage::fromNotification($notification)`.
    pub fn from_notification(notification: &SharedNotification) -> Self {
        let message = Self::new(
            &notification.get_subject(),
            &notification.get_content(),
            None,
        );
        message.notification.set(Some(Arc::clone(notification)));
        message
    }

    /// `subject($subject)`.
    pub fn set_subject(&self, subject: &str) -> &Self {
        self.subject.set(subject.to_owned());
        self
    }

    /// `content($content)`.
    pub fn set_content(&self, content: &str) -> &Self {
        self.content.set(content.to_owned());
        self
    }

    /// `getContent()`.
    pub fn get_content(&self) -> String {
        self.content.get()
    }

    /// The options.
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
    pub fn get_notification(&self) -> Option<SharedNotification> {
        self.notification.get()
    }
}

impl MessageInterface for PushMessage {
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

impl PhpObject for PushMessage {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            "subject",
            php2rs_compatibility_tools::value::Value::from(self.subject.get()),
        );
        properties.insert(
            "content",
            php2rs_compatibility_tools::value::Value::from(self.content.get()),
        );
        properties.insert("transport", text(self.transport.get()));
        properties
    }
}
