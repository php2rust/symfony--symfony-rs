//! Port of Symfony\Component\Scheduler\ScheduleProviderInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler ScheduleProviderInterface.php

use std::sync::Arc;

use crate::schedule::Schedule;

/// `ScheduleProviderInterface`.
pub trait ScheduleProviderInterface: Send + Sync {
    /// `getSchedule()`.
    fn get_schedule(&self) -> Arc<Schedule>;
}
