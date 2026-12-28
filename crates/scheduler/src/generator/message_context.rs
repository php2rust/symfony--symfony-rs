//! Port of Symfony\Component\Scheduler\Generator\MessageContext.php: the
//! run a message belongs to.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Generator/MessageContext.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};

use crate::trigger::{Trigger, TriggerObject};

/// `MessageContext` (readonly properties).
#[derive(Debug, Clone)]
pub struct MessageContext {
    /// `$name`: the generator's name.
    pub name: String,
    /// `$id`: the recurring message's id.
    pub id: String,
    /// `$trigger`.
    pub trigger: Trigger,
    /// `$triggeredAt`: when the run was due.
    pub triggered_at: DateTimeImmutable,
    /// `$nextTriggerAt`: the next run, if any.
    pub next_trigger_at: Option<DateTimeImmutable>,
}

impl MessageContext {
    /// `MessageContext::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\Generator\\MessageContext";

    /// `new MessageContext($name, $id, $trigger, $triggeredAt, $nextTriggerAt)`.
    pub fn new(
        name: impl Into<String>,
        id: impl Into<String>,
        trigger: Trigger,
        triggered_at: DateTimeImmutable,
        next_trigger_at: Option<DateTimeImmutable>,
    ) -> Self {
        Self {
            name: name.into(),
            id: id.into(),
            trigger,
            triggered_at,
            next_trigger_at,
        }
    }
}

impl PhpObject for MessageContext {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let date = |date: &DateTimeImmutable| Value::new_object(date.clone());
        let mut properties = PhpArray::new();
        properties.insert("name", Value::from(self.name.as_str()));
        properties.insert("id", Value::from(self.id.as_str()));
        properties.insert("trigger", TriggerObject::value(self.trigger.clone()));
        properties.insert("triggeredAt", date(&self.triggered_at));
        properties.insert(
            "nextTriggerAt",
            self.next_trigger_at.as_ref().map_or(Value::Null, date),
        );
        properties
    }
}
