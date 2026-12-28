//! Port of Symfony\Component\Scheduler\Trigger\StatefulTriggerInterface.php:
//! a trigger that starts from the time the schedule started.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Trigger/StatefulTriggerInterface.php

use php2rs_compatibility_tools::date::DateTimeImmutable;

/// `StatefulTriggerInterface`.
pub trait StatefulTriggerInterface {
    /// `continue($startedAt)`.
    fn continue_from(&self, started_at: &DateTimeImmutable);
}
