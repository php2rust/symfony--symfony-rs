//! Port of Symfony\Component\Scheduler\Trigger\JitterTrigger.php: adds a
//! random delay of up to some seconds to the runs of another trigger.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Trigger/JitterTrigger.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use rand::Rng;

use super::abstract_decorated_trigger::continue_inner;
use super::periodical_trigger::date_error;
use super::stateful_trigger_interface::StatefulTriggerInterface;
use super::trigger_interface::{Trigger, TriggerInterface};
use crate::exception::Result;

/// `JitterTrigger`.
#[derive(Debug)]
pub struct JitterTrigger {
    trigger: Trigger,
    max_seconds: i64,
}

/// `new \DateInterval(sprintf('PT%sS', $seconds))`.
fn seconds(seconds: i64) -> DateInterval {
    DateInterval {
        s: seconds,
        ..DateInterval::default()
    }
}

impl JitterTrigger {
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\Trigger\\JitterTrigger";

    /// `new JitterTrigger($trigger, $maxSeconds)` (60 by default).
    pub const fn new(trigger: Trigger, max_seconds: Option<i64>) -> Self {
        Self {
            trigger,
            max_seconds: match max_seconds {
                Some(s) => s,
                None => 60,
            },
        }
    }
}

impl TriggerInterface for JitterTrigger {
    fn to_php_string(&self) -> String {
        format!(
            "{} with 0-{} second jitter",
            self.trigger.to_php_string(),
            self.max_seconds
        )
    }

    fn class(&self) -> &str {
        Self::CLASS
    }

    fn as_stateful(&self) -> Option<&dyn StatefulTriggerInterface> {
        Some(self)
    }

    fn decorated(&self) -> Option<&Trigger> {
        Some(&self.trigger)
    }

    fn get_next_run_date(&self, run: &DateTimeImmutable) -> Result<Option<DateTimeImmutable>> {
        // The run includes the jitter: go back to the actual time.
        let without_jitter = run
            .sub(&seconds(self.max_seconds))
            .map_err(|e| date_error(&e))?;
        let Some(mut next) = self.trigger.get_next_run_date(&without_jitter)? else {
            return Ok(None);
        };
        // The run that just ran: go on to the next one.
        while next <= *run {
            let Some(advanced) = self.trigger.get_next_run_date(&next)? else {
                return Ok(None);
            };
            // The decorated trigger no longer advances.
            if advanced <= next {
                break;
            }
            next = advanced;
        }
        let jitter = rand::thread_rng().gen_range(0..=self.max_seconds.max(0));
        next.add(&seconds(jitter))
            .map(Some)
            .map_err(|e| date_error(&e))
    }
}

impl StatefulTriggerInterface for JitterTrigger {
    fn continue_from(&self, started_at: &DateTimeImmutable) {
        continue_inner(&self.trigger, started_at);
    }
}
