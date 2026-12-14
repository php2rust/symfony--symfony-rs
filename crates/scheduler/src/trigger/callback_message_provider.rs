//! Port of Symfony\Component\Scheduler\Trigger\CallbackMessageProvider.php:
//! the messages a callback gives for the run.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Trigger/CallbackMessageProvider.php

use std::fmt;

use super::message_provider_interface::{MessageProviderInterface, Messages};
use crate::generator::message_context::MessageContext;

/// The callback: `callable(MessageContext): iterable<object>`.
pub type MessagesCallback = dyn Fn(&MessageContext) -> Messages + Send + Sync;

/// `CallbackMessageProvider`.
pub struct CallbackMessageProvider {
    callback: Box<MessagesCallback>,
    id: String,
    description: String,
}

impl fmt::Debug for CallbackMessageProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CallbackMessageProvider")
            .field("id", &self.id)
            .field("description", &self.description)
            .finish_non_exhaustive()
    }
}

impl CallbackMessageProvider {
    /// `CallbackMessageProvider::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Scheduler\\Trigger\\CallbackMessageProvider";

    /// `new CallbackMessageProvider($callback, $id, $description)`.
    pub fn new(
        callback: impl Fn(&MessageContext) -> Messages + Send + Sync + 'static,
        id: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            callback: Box::new(callback),
            id: id.into(),
            description: description.into(),
        }
    }
}

impl MessageProviderInterface for CallbackMessageProvider {
    fn get_messages(&self, context: &MessageContext) -> Messages {
        (self.callback)(context)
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
