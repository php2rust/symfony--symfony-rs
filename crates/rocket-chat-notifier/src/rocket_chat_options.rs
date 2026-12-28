//! Port of Symfony\Component\Notifier\Bridge\RocketChat\RocketChatOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rocket-chat-notifier RocketChatOptions.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;

/// `final class RocketChatOptions implements MessageOptionsInterface`.
#[derive(Debug, Clone, Default)]
pub struct RocketChatOptions {
    channel: Option<String>,
    attachments: PhpArray,
    payload: PhpArray,
}

impl RocketChatOptions {
    /// `RocketChatOptions::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\RocketChat\\RocketChatOptions";

    /// `new RocketChatOptions($attachments, $payload)`.
    #[must_use]
    pub fn new(attachments: PhpArray, payload: PhpArray) -> Self {
        Self {
            channel: None,
            attachments,
            payload,
        }
    }

    /// `channel($channel)`.
    #[must_use]
    pub fn channel(mut self, channel: &str) -> Self {
        self.channel = Some(channel.to_owned());
        self
    }
}

impl MessageOptionsInterface for RocketChatOptions {
    /// `toArray()`: the payload, with the attachments (one attachment
    /// becomes a list of one).
    fn to_array(&self) -> PhpArray {
        if self.attachments.is_empty() {
            return self.payload.clone();
        }

        let attachments = if self.attachments.is_list() {
            self.attachments.clone()
        } else {
            PhpArray::list([Value::Array(self.attachments.clone())])
        };
        let mut array = self.payload.clone();
        array.union(&PhpArray::from_iter([(
            "attachments",
            Value::Array(attachments),
        )]));
        array
    }

    fn recipient_id(&self) -> Option<String> {
        self.channel.clone()
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
