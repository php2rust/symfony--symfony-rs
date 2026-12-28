//! Port of Symfony\Component\Scheduler\Trigger\ExcludeTimeTrigger.php:
//! skips the runs of another trigger between two dates.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Trigger/ExcludeTimeTrigger.php

use php2rs_compatibility_tools::date::DateTimeImmutable;

use super::abstract_decorated_trigger::continue_inner;
use super::stateful_trigger_interface::StatefulTriggerInterface;
use super::trigger_interface::{Trigger, TriggerInterface};
use crate::exception::Result;

/// `ExcludeTimeTrigger`.
#[derive(Debug)]
pub struct ExcludeTimeTrigger {
    inner: Trigger,
    from: DateTimeImmutable,
    until: DateTimeImmutable,
}

impl ExcludeTimeTrigger {
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\Trigger\\ExcludeTimeTrigger";

    /// `new ExcludeTimeTrigger($inner, $from, $until)`.
    pub const fn new(inner: Trigger, from: DateTimeImmutable, until: DateTimeImmutable) -> Self {
        Self { inner, from, until }
    }
}

impl TriggerInterface for ExcludeTimeTrigger {
    fn to_php_string(&self) -> String {
        format!(
            "{}, excluding from {} until {}",
            self.inner.to_php_string(),
            self.from.format("Y-m-d\\TH:i:sP"),
            self.until.format("Y-m-d\\TH:i:sP")
        )
    }

    fn class(&self) -> &str {
        Self::CLASS
    }

    fn as_stateful(&self) -> Option<&dyn StatefulTriggerInterface> {
        Some(self)
    }

    fn decorated(&self) -> Option<&Trigger> {
        Some(&self.inner)
    }

    fn get_next_run_date(&self, run: &DateTimeImmutable) -> Result<Option<DateTimeImmutable>> {
        let next = self.inner.get_next_run_date(run)?;
        // `null >= $from` is false.
        if next
            .as_ref()
            .is_some_and(|n| *n >= self.from && *n <= self.until)
        {
            return self.inner.get_next_run_date(&self.until);
        }
        Ok(next)
    }
}

impl StatefulTriggerInterface for ExcludeTimeTrigger {
    fn continue_from(&self, started_at: &DateTimeImmutable) {
        continue_inner(&self.inner, started_at);
    }
}
