//! Port of symfony/notifier Message/SmsMessage.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Message/SmsMessage.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject};

use super::{Field, MessageInterface, SharedOptions, text};
use crate::notification::SharedNotification;
use crate::recipient::RecipientInterface;
use crate::{Error, Result};

/// `class SmsMessage implements MessageInterface, FromNotificationInterface`.
#[derive(Debug)]
pub struct SmsMessage {
    phone: Field<String>,
    subject: Field<String>,
    from: Field<String>,
    options: Field<Option<SharedOptions>>,
    transport: Field<Option<String>>,
    notification: Field<Option<SharedNotification>>,
}

fn needs_phone() -> Error {
    Error::invalid_argument(format!(
        "\"{}\" needs a phone number, it cannot be empty.",
        SmsMessage::CLASS
    ))
}

impl SmsMessage {
    /// `SmsMessage::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Message\\SmsMessage";

    /// `new SmsMessage($phone, $subject, $from, $options)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty phone number.
    pub fn new(
        phone: &str,
        subject: &str,
        from: &str,
        options: Option<SharedOptions>,
    ) -> Result<Self> {
        if phone.is_empty() {
            return Err(needs_phone());
        }
        Ok(Self {
            phone: Field::new(phone.to_owned()),
            subject: Field::new(subject.to_owned()),
            from: Field::new(from.to_owned()),
            options: Field::new(options),
            transport: Field::new(None),
            notification: Field::new(None),
        })
    }

    /// `SmsMessage::fromNotification($notification, $recipient)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty phone number; a
    /// `TypeError` (as a logic error) for a recipient that is not a
    /// `SmsRecipientInterface`.
    pub fn from_notification(
        notification: &SharedNotification,
        recipient: &dyn RecipientInterface,
    ) -> Result<Self> {
        let Some(phone) = recipient.phone() else {
            return Err(Error::other(
                vec![
                    "TypeError".to_owned(),
                    "Error".to_owned(),
                    "Throwable".to_owned(),
                ],
                format!(
                    "{}::fromNotification(): Argument #2 ($recipient) must be of type Symfony\\Component\\Notifier\\Recipient\\SmsRecipientInterface, {} given",
                    Self::CLASS,
                    recipient.class()
                ),
            ));
        };
        let message = Self::new(&phone, &notification.get_subject(), "", None)?;
        message.notification.set(Some(Arc::clone(notification)));
        Ok(message)
    }

    /// `phone($phone)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty phone number.
    pub fn set_phone(&self, phone: &str) -> Result<&Self> {
        if phone.is_empty() {
            return Err(needs_phone());
        }
        self.phone.set(phone.to_owned());
        Ok(self)
    }

    /// `getPhone()`.
    pub fn get_phone(&self) -> String {
        self.phone.get()
    }

    /// `subject($subject)`.
    pub fn set_subject(&self, subject: &str) -> &Self {
        self.subject.set(subject.to_owned());
        self
    }

    /// `transport($transport)`.
    pub fn set_transport(&self, transport: Option<&str>) -> &Self {
        self.transport.set(transport.map(str::to_owned));
        self
    }

    /// `from($from)`.
    pub fn set_from(&self, from: &str) -> &Self {
        self.from.set(from.to_owned());
        self
    }

    /// `getFrom()`.
    pub fn get_from(&self) -> String {
        self.from.get()
    }

    /// `options($options)`.
    pub fn set_options(&self, options: SharedOptions) -> &Self {
        self.options.set(Some(options));
        self
    }

    /// `getNotification()`.
    pub fn get_notification(&self) -> Option<SharedNotification> {
        self.notification.get()
    }
}

impl MessageInterface for SmsMessage {
    fn recipient_id(&self) -> Option<String> {
        Some(self.phone.get())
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

impl PhpObject for SmsMessage {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            "phone",
            php2rs_compatibility_tools::value::Value::from(self.phone.get()),
        );
        properties.insert(
            "subject",
            php2rs_compatibility_tools::value::Value::from(self.subject.get()),
        );
        properties.insert(
            "from",
            php2rs_compatibility_tools::value::Value::from(self.from.get()),
        );
        properties.insert("transport", text(self.transport.get()));
        properties
    }
}
