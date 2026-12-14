//! Port of the symfony/scheduler component: recurring messages, their
//! triggers (periodical, cron, callback, jitter, excluded times), the
//! schedule, the checkpoint shared by workers, the message generator and
//! the scheduler that runs messages without Messenger. See README.md for
//! the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod event;
pub mod exception;
pub mod generator;
mod php;
pub mod recurring_message;
pub mod schedule;
pub mod schedule_provider_interface;
pub mod scheduler;
pub mod trigger;

pub use exception::{Error, Result};
pub use recurring_message::{Message, RecurringMessage};
pub use schedule::Schedule;
pub use schedule_provider_interface::ScheduleProviderInterface;
pub use scheduler::{Handler, Scheduler, Stopper};
