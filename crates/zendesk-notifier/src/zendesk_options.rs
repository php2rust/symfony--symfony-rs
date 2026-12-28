//! Port of Symfony\Component\Notifier\Bridge\Zendesk\ZendeskOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/zendesk-notifier ZendeskOptions.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;

/// `final class ZendeskOptions implements MessageOptionsInterface`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ZendeskOptions {
    priority: Option<String>,
}

impl ZendeskOptions {
    /// `ZendeskOptions::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Zendesk\\ZendeskOptions";

    /// `new ZendeskOptions($priority)`.
    #[must_use]
    pub fn new(priority: Option<&str>) -> Self {
        Self {
            priority: priority.map(str::to_owned),
        }
    }

    /// `priority($priority)`.
    #[must_use]
    pub fn priority(mut self, priority: &str) -> Self {
        self.priority = Some(priority.to_owned());
        self
    }
}

impl MessageOptionsInterface for ZendeskOptions {
    fn to_array(&self) -> PhpArray {
        let mut array = PhpArray::new();
        array.insert(
            "priority",
            self.priority.as_deref().map_or(Value::Null, Value::from),
        );
        array
    }

    fn recipient_id(&self) -> Option<String> {
        None
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
