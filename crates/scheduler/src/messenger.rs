//! The scheduler as a symfony/messenger transport (feature `messenger`):
//! the stamp on each scheduled message, the transport that reads a
//! schedule, its factory, the handler of service calls, and the
//! scheduler error as a messenger `\Throwable`.
//!
//! Upstream: none

mod scheduled_stamp;
mod scheduler_transport;
mod scheduler_transport_factory;
#[cfg(feature = "serializer")]
mod scheduler_trigger_normalizer;
mod service_call_message;
mod service_call_message_handler;
mod throwable;

pub use scheduled_stamp::{ScheduledStamp, register_classes};
pub use scheduler_transport::SchedulerTransport;
pub use scheduler_transport_factory::{ScheduleProviders, SchedulerTransportFactory};
#[cfg(feature = "serializer")]
pub use scheduler_trigger_normalizer::SchedulerTriggerNormalizer;
pub use service_call_message::{SERVICE_CALL_MESSAGE, ServiceCallMessage};
pub use service_call_message_handler::{ServiceCallMessageHandler, Services, call};
pub use throwable::SchedulerThrowable;
