//! The scheduler as a symfony/messenger transport (feature `messenger`):
//! the stamp on each scheduled message, the transport that reads a
//! schedule, its factory, and the scheduler error as a messenger
//! `\Throwable`.
//!
//! Upstream: none

mod scheduled_stamp;
mod scheduler_transport;
mod scheduler_transport_factory;
mod throwable;

pub use scheduled_stamp::ScheduledStamp;
pub use scheduler_transport::SchedulerTransport;
pub use scheduler_transport_factory::{ScheduleProviders, SchedulerTransportFactory};
pub use throwable::SchedulerThrowable;
