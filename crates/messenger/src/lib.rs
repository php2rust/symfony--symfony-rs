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

pub mod container;
pub mod envelope;
pub mod event;
pub mod exception;
pub mod handle_trait;
pub mod handler;
pub mod message_bus;
pub mod middleware;
pub mod retry;
pub mod routable_message_bus;
pub mod stamp;
pub mod transport;

pub use envelope::Envelope;
pub use handle_trait::HandleTrait;
pub use message_bus::{MessageBus, MessageBusInterface};
pub use routable_message_bus::{BusLocator, RoutableMessageBus};

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;
