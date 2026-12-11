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
pub mod handler;
pub mod message_bus;
pub mod middleware;
pub mod stamp;

pub use envelope::Envelope;
pub use message_bus::{MessageBus, MessageBusInterface};

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;
