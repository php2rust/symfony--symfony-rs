//! Port of Symfony\Component\Scheduler\Generator\MessageContext.php: the
//! run a message belongs to.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Generator/MessageContext.php

use php_date::DateTimeImmutable;

use crate::trigger::Trigger;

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
