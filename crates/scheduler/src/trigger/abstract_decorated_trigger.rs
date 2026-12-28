//! Port of Symfony\Component\Scheduler\Trigger\AbstractDecoratedTrigger.php:
//! a trigger around another one.
//!
//! A decorating trigger implements [`TriggerInterface::decorated`] and
//! [`TriggerInterface::as_stateful`] (with [`continue_inner`]); `inner()`
//! and `decorators()` are the functions here.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Trigger/AbstractDecoratedTrigger.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;

use super::trigger_interface::Trigger;

/// `continue($startedAt)`: passed to the decorated trigger when it is
/// stateful.
pub fn continue_inner(inner: &Trigger, started_at: &DateTimeImmutable) {
    if let Some(stateful) = inner.as_stateful() {
        stateful.continue_from(started_at);
    }
}

/// `$trigger->inner()`: the innermost trigger that decorates none.
pub fn inner(trigger: &Trigger) -> Trigger {
    let mut inner = Arc::clone(trigger.decorated().unwrap_or(trigger));
    while let Some(next) = inner.decorated().cloned() {
        inner = next;
    }
    inner
}

/// `iterator_to_array($trigger->decorators())`: the trigger, then each
/// decorating trigger it decorates.
pub fn decorators(trigger: &Trigger) -> Vec<Trigger> {
    let mut all = vec![Arc::clone(trigger)];
    let mut inner = trigger.decorated().cloned();
    while let Some(next) = inner {
        if next.decorated().is_none() {
            break;
        }
        inner = next.decorated().cloned();
        all.push(next);
    }
    all
}
