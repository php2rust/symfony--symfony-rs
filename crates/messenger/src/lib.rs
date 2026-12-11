//! Port of the symfony/messenger component: a message bus with
//! middleware, handlers, stamps and transports.
//!
//! Messages are PHP objects ([`php_value::Object`]); handlers are
//! closures over PHP values; errors are PHP throwables
//! ([`exception::Throwable`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod envelope;
pub mod exception;
pub mod handle_trait;
pub mod handler;
pub mod message_bus;
pub mod middleware;
pub mod retry;
pub mod routable_message_bus;
pub mod stamp;

pub use envelope::Envelope;
pub use handle_trait::HandleTrait;
pub use message_bus::{MessageBus, MessageBusInterface};
pub use routable_message_bus::{BusLocator, BusMap, RoutableMessageBus};

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;
