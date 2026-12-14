//! Port of Symfony\Component\Messenger\MessageBus.php and
//! MessageBusInterface.php: dispatches a message through the middleware.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger MessageBus.php MessageBusInterface.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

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

/// What gives the middleware of an `\IteratorAggregate`, at each
/// dispatch (`getIterator()`).
pub type MiddlewareAggregate = Arc<dyn Fn() -> Vec<Middleware> + Send + Sync>;

/// The middleware: a list, a lazy iterator read on the first dispatch, or
/// an `\IteratorAggregate` read at each dispatch.
enum Aggregate {
    List(Vec<Middleware>),
    Lazy(Option<LazyMiddleware>),
    Aggregated(MiddlewareAggregate),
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

    /// The same for an `\IteratorAggregate` (a container's
    /// `RewindableGenerator`): `aggregate` gives the middleware at each
    /// dispatch.
    pub fn aggregate(aggregate: MiddlewareAggregate) -> Self {
        Self {
            middleware: Mutex::new(Aggregate::Aggregated(aggregate)),
        }
    }

    fn middleware(&self) -> Vec<Middleware> {
        let aggregate = {
            let mut aggregate = self
                .middleware
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if let Aggregate::Lazy(iterator) = &mut *aggregate {
                let list = iterator.take().map_or_else(Vec::new, Iterator::collect);
                *aggregate = Aggregate::List(list);
            }
            match &*aggregate {
                Aggregate::List(list) => return list.clone(),
                Aggregate::Lazy(_) => return Vec::new(),
                Aggregate::Aggregated(aggregate) => Arc::clone(aggregate),
            }
        };
        // Unlocked: the aggregate may make services that dispatch.
        aggregate()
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
