//! Port of Symfony\Component\Scheduler\Generator\CheckpointInterface.php:
//! the last run of a schedule, shared between workers.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Generator/CheckpointInterface.php

use std::fmt::Debug;

use php2rs_compatibility_tools::date::DateTimeImmutable;

use crate::exception::Result;

/// `CheckpointInterface`. A checkpoint is a shared object: its methods
/// take `&self` and change it through a lock.
pub trait CheckpointInterface: Send + Sync + Debug {
    /// `acquire($now)`: whether this worker may run the schedule now.
    ///
    /// # Errors
    ///
    /// A lock or cache error, or a `RuntimeException` when the state
    /// cannot be saved.
    fn acquire(&self, now: &DateTimeImmutable) -> Result<bool>;

    /// `from()`: when the schedule started.
    fn from(&self) -> DateTimeImmutable;

    /// `time()`: the time of the last run.
    fn time(&self) -> DateTimeImmutable;

    /// `index()`: the index of the last message run at `time()`.
    fn index(&self) -> i64;

    /// `save($time, $index)`.
    ///
    /// # Errors
    ///
    /// A `RuntimeException` when the cache cannot save the state.
    fn save(&self, time: &DateTimeImmutable, index: i64) -> Result<()>;

    /// `release($now, $nextTime)`.
    ///
    /// # Errors
    ///
    /// A lock error.
    fn release(&self, now: &DateTimeImmutable, next_time: Option<&DateTimeImmutable>)
    -> Result<()>;
}
