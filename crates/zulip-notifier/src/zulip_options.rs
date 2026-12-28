//! Port of Symfony\Component\Notifier\Bridge\Zulip\ZulipOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/zulip-notifier ZulipOptions.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;

/// `final class ZulipOptions implements MessageOptionsInterface`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ZulipOptions {
    topic: Option<String>,
    recipient: Option<String>,
}

impl ZulipOptions {
    /// `ZulipOptions::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Zulip\\ZulipOptions";

    /// `new ZulipOptions($topic, $recipient)`.
    #[must_use]
    pub fn new(topic: Option<&str>, recipient: Option<&str>) -> Self {
        Self {
            topic: topic.map(str::to_owned),
            recipient: recipient.map(str::to_owned),
        }
    }

    /// `topic($topic)`: returns `$this`.
    pub fn topic(&mut self, topic: &str) -> &mut Self {
        self.topic = Some(topic.to_owned());
        self
    }
}

impl MessageOptionsInterface for ZulipOptions {
    fn to_array(&self) -> PhpArray {
        let mut array = PhpArray::new();
        array.insert(
            "topic",
            self.topic.as_deref().map_or(Value::Null, Value::from),
        );
        array.insert(
            "recipient",
            self.recipient.as_deref().map_or(Value::Null, Value::from),
        );
        array
    }

    fn recipient_id(&self) -> Option<String> {
        self.recipient.clone()
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
