//! Port of the symfony/messenger component: a message bus with
//! middleware, handlers, stamps and transports.
//!
//! Messages are PHP objects ([`php2rs_compatibility_tools::value::Object`]); handlers are
//! closures over PHP values; errors are PHP throwables
//! ([`exception::Throwable`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod attribute;
pub mod batch_dispatcher;
pub mod bundle;
#[cfg(feature = "console")]
pub mod command;
pub mod container;
pub mod cooldown;
#[cfg(feature = "data-collector")]
pub mod data_collector;
pub mod dependency_injection;
pub mod envelope;
pub mod event;
pub mod event_listener;
pub mod exception;
pub mod execution;
pub mod failure;
pub mod handle_trait;
pub mod handler;
pub mod inbox;
pub mod message;
pub mod message_bus;
pub mod middleware;
pub mod redispatch_message;
pub mod retry;
pub mod routable_message_bus;
#[cfg(feature = "console")]
pub mod run_command;
pub mod stamp;
pub mod traceable_message_bus;
pub mod transport;
pub mod worker;
pub mod worker_restarter;

pub use batch_dispatcher::BatchDispatcher;
pub use envelope::Envelope;
pub use handle_trait::HandleTrait;
pub use message_bus::{MessageBus, MessageBusInterface};
pub use routable_message_bus::{BusLocator, RoutableMessageBus, RoutableMessageBusInterface};
pub use traceable_message_bus::TraceableMessageBus;
pub use worker::{Worker, WorkerMetadata};
pub use worker_restarter::WorkerRestarter;

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;
