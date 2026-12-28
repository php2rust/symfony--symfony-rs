//! Port of Symfony\Component\Scheduler\Trigger\TriggerInterface.php: when
//! a recurring message runs next.
//!
//! A trigger is shared (`Arc`), as PHP shares the object: the message
//! context and the trigger heap hold the same one.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Trigger/TriggerInterface.php

use std::any::Any;
use std::fmt::Debug;
use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::PhpArray;

use super::stateful_trigger_interface::StatefulTriggerInterface;
use crate::exception::Result;

/// `TriggerInterface` (also `\Stringable`).
pub trait TriggerInterface: Any + Send + Sync + Debug {
    /// `__toString()`: the trigger's description.
    fn to_php_string(&self) -> String;

    /// `getNextRunDate($run)`: the run after `run`, or `None` when there is
    /// none.
    ///
    /// # Errors
    ///
    /// What the trigger throws (an `InvalidArgumentException` for an
    /// interval that does not move the date forward, ...).
    fn get_next_run_date(&self, run: &DateTimeImmutable) -> Result<Option<DateTimeImmutable>>;

    /// `$trigger::class`.
    fn class(&self) -> &str;

    /// The properties `serialize()` writes, for a trigger that has some as
    /// PHP values.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    /// `$trigger instanceof StatefulTriggerInterface`, as one.
    fn as_stateful(&self) -> Option<&dyn StatefulTriggerInterface> {
        None
    }

    /// `$trigger instanceof AbstractDecoratedTrigger`: the decorated
    /// trigger.
    fn decorated(&self) -> Option<&Trigger> {
        None
    }
}

/// A shared trigger.
pub type Trigger = Arc<dyn TriggerInterface>;

/// `$a === $b` for two triggers.
pub fn same_trigger(a: &Trigger, b: &Trigger) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b))
}

impl dyn TriggerInterface {
    /// The trigger as a `T`, when it is one.
    pub fn downcast_ref<T: TriggerInterface>(&self) -> Option<&T> {
        (self as &dyn Any).downcast_ref::<T>()
    }
}
