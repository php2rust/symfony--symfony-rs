//! Port of Symfony\Component\Messenger\MessageBus.php and
//! MessageBusInterface.php: dispatches a message through the middleware.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger MessageBus.php MessageBusInterface.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Object, Value};

use crate::Envelope;
use crate::exception::{
    ExceptionClass, HandlerFailedException, MessengerException, Result, WrappedExceptions as _,
    downcast,
};
use crate::handler::HandlersLocator;
use crate::middleware::{Middleware, StackMiddleware};
use crate::stamp::{ReceivedStamp, Stamp};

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
    message_types: Vec<String>,
    unwrap_exceptions: bool,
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
    pub const fn new(middleware: Vec<Middleware>) -> Self {
        Self::of(Aggregate::List(middleware))
    }

    const fn of(middleware: Aggregate) -> Self {
        Self {
            middleware: Mutex::new(middleware),
            message_types: Vec::new(),
            unwrap_exceptions: false,
        }
    }

    /// The same with `$messageTypes`: the types of the messages the
    /// application can dispatch on this bus, any type when empty.
    #[must_use]
    pub fn with_message_types(mut self, message_types: Vec<String>) -> Self {
        self.message_types = message_types;
        self
    }

    /// The same with `$unwrapExceptions`: whether the application gets the
    /// exception of the failing handler instead of a
    /// `HandlerFailedException`.
    #[must_use]
    pub const fn with_unwrap_exceptions(mut self, unwrap_exceptions: bool) -> Self {
        self.unwrap_exceptions = unwrap_exceptions;
        self
    }

    fn is_dispatchable(&self, message: &Object) -> bool {
        self.message_types
            .iter()
            .any(|r#type| HandlersLocator::is_instance(message, r#type))
    }

    /// The same for an `\Iterator` (a generator): read on the first
    /// dispatch, then kept.
    pub fn lazy(middleware: impl Iterator<Item = Middleware> + Send + 'static) -> Self {
        Self::of(Aggregate::Lazy(Some(Box::new(middleware))))
    }

    /// The same for an `\IteratorAggregate` (a container's
    /// `RewindableGenerator`): `aggregate` gives the middleware at each
    /// dispatch.
    pub fn aggregate(aggregate: MiddlewareAggregate) -> Self {
        Self::of(Aggregate::Aggregated(aggregate))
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
        // a received message is left alone: a decoding failure reaches the bus as a placeholder, and the worker needs the HandlerFailedException
        let from_application = envelope.last(ReceivedStamp::CLASS).is_none();

        if from_application
            && !self.message_types.is_empty()
            && crate::middleware::decoding_failure(&envelope).is_none()
            && !self.is_dispatchable(envelope.get_message())
        {
            return Err(MessengerException::new(
                ExceptionClass::InvalidArgument,
                format!(
                    "This bus only dispatches messages of type \"{}\", \"{}\" given.",
                    self.message_types.join("\" or \""),
                    Value::Object(Arc::clone(envelope.get_message())).debug_type()
                ),
            )
            .into());
        }

        let mut iterator = self.middleware().into_iter();
        let Some(first) = iterator.next() else {
            return Ok(envelope);
        };
        let stack = StackMiddleware::new(Some(Box::new(iterator)));

        first.handle(envelope, &stack).map_err(|e| {
            if from_application
                && self.unwrap_exceptions
                && let Some(failed) = downcast::<HandlerFailedException>(&e)
                && let [(_, exception)] = &failed.get_wrapped_exceptions(None, false)[..]
            {
                return Arc::clone(exception);
            }
            e
        })
    }
}
