//! Port of Symfony\Component\Messenger\MessageBus.php and
//! MessageBusInterface.php: dispatches a message through the middleware.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger MessageBus.php MessageBusInterface.php

use std::fmt;
use std::sync::{Mutex, PoisonError};

use php_value::Object;

use crate::Envelope;
use crate::exception::Result;
use crate::middleware::{Middleware, StackMiddleware};
use crate::stamp::Stamp;

/// `MessageBusInterface`.
pub trait MessageBusInterface: Send + Sync {
    /// `dispatch($message, $stamps)`: `message` may be an [`Envelope`].
    ///
    /// # Errors
    ///
    /// What the middleware throw.
    ///
    /// The caller's location reaches [`crate::TraceableMessageBus`]
    /// through every bus that decorates it (`#[track_caller]`), as PHP's
    /// backtrace does.
    #[track_caller]
    fn dispatch(&self, message: Object, stamps: Vec<Stamp>) -> Result<Envelope>;
}

type LazyMiddleware = Box<dyn Iterator<Item = Middleware> + Send>;

/// The middleware, read from a lazy iterator on the first dispatch.
enum Aggregate {
    List(Vec<Middleware>),
    Lazy(Option<LazyMiddleware>),
}

/// `MessageBus`.
pub struct MessageBus {
    middleware: Mutex<Aggregate>,
}

impl fmt::Debug for MessageBus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MessageBus").finish_non_exhaustive()
    }
}

impl Default for MessageBus {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl MessageBus {
    /// `new MessageBus($middlewareHandlers)` for an array (or an
    /// `\IteratorAggregate`).
    pub fn new(middleware: Vec<Middleware>) -> Self {
        Self {
            middleware: Mutex::new(Aggregate::List(middleware)),
        }
    }

    /// The same for an `\Iterator` (a generator): read on the first
    /// dispatch, then kept.
    pub fn lazy(middleware: impl Iterator<Item = Middleware> + Send + 'static) -> Self {
        Self {
            middleware: Mutex::new(Aggregate::Lazy(Some(Box::new(middleware)))),
        }
    }

    fn middleware(&self) -> Vec<Middleware> {
        let mut aggregate = self
            .middleware
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Aggregate::Lazy(iterator) = &mut *aggregate {
            let list = iterator.take().map_or_else(Vec::new, Iterator::collect);
            *aggregate = Aggregate::List(list);
        }
        match &*aggregate {
            Aggregate::List(list) => list.clone(),
            Aggregate::Lazy(_) => Vec::new(),
        }
    }
}

impl MessageBusInterface for MessageBus {
    fn dispatch(&self, message: Object, stamps: Vec<Stamp>) -> Result<Envelope> {
        let envelope = Envelope::wrap(message, stamps);
        let mut iterator = self.middleware().into_iter();
        let Some(first) = iterator.next() else {
            return Ok(envelope);
        };
        let stack = StackMiddleware::new(Some(Box::new(iterator)));
        first.handle(envelope, &stack)
    }
}
