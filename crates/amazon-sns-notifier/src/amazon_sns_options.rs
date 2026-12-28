//! Port of Symfony\Component\Notifier\Bridge\AmazonSns\AmazonSnsOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amazon-sns-notifier AmazonSnsOptions.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;

/// `final class AmazonSnsOptions implements MessageOptionsInterface`: the
/// options are `PublishInput` fields.
#[derive(Debug, Clone, Default)]
pub struct AmazonSnsOptions {
    recipient: String,
    options: PhpArray,
}

impl AmazonSnsOptions {
    /// `AmazonSnsOptions::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\AmazonSns\\AmazonSnsOptions";

    /// `new AmazonSnsOptions($recipient, $options)`.
    #[must_use]
    pub fn new(recipient: &str, options: PhpArray) -> Self {
        Self {
            recipient: recipient.to_owned(),
            options,
        }
    }

    /// `recipient($topic)`: the Topic ARN of the SNS message.
    #[must_use]
    pub fn recipient(mut self, topic: &str) -> Self {
        topic.clone_into(&mut self.recipient);
        self
    }

    /// `subject($subject)` (`PublishInput::$subject`).
    #[must_use]
    pub fn subject(mut self, subject: &str) -> Self {
        self.options.insert("Subject", Value::from(subject));
        self
    }

    /// `messageStructure($messageStructure)`
    /// (`PublishInput::$messageStructure`).
    #[must_use]
    pub fn message_structure(mut self, message_structure: &str) -> Self {
        self.options
            .insert("MessageStructure", Value::from(message_structure));
        self
    }
}

impl MessageOptionsInterface for AmazonSnsOptions {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }

    fn recipient_id(&self) -> Option<String> {
        Some(self.recipient.clone())
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
