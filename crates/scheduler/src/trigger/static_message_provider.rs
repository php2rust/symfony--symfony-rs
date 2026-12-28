//! Port of Symfony\Component\Scheduler\Trigger\StaticMessageProvider.php:
//! the same messages on every run.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Trigger/StaticMessageProvider.php

use php2rs_compatibility_tools::value::Object;

use super::message_provider_interface::{MessageProviderInterface, Messages};
use crate::generator::message_context::MessageContext;

/// `StaticMessageProvider`.
#[derive(Debug, Clone)]
pub struct StaticMessageProvider {
    messages: Vec<Object>,
    id: String,
    description: String,
}

impl StaticMessageProvider {
    /// `StaticMessageProvider::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\Trigger\\StaticMessageProvider";

    /// `new StaticMessageProvider($messages, $id, $description)`.
    pub fn new(
        messages: Vec<Object>,
        id: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            messages,
            id: id.into(),
            description: description.into(),
        }
    }
}

impl MessageProviderInterface for StaticMessageProvider {
    fn get_messages(&self, _context: &MessageContext) -> Messages {
        Messages::List(self.messages.clone())
    }

    fn get_id(&self) -> String {
        self.id.clone()
    }

    fn class(&self) -> &str {
        Self::CLASS
    }

    /// `$this->description ?: $this->id`.
    fn to_php_string(&self) -> Option<String> {
        Some(if self.description.is_empty() {
            self.id.clone()
        } else {
            self.description.clone()
        })
    }
}
