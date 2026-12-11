//! Port of `TraceableMiddleware` and its `TraceableStack`: times each
//! middleware of a bus with a stopwatch.
//!
//! The stopwatch is a [`StopwatchInterface`]: the methods of
//! `Symfony\Component\Stopwatch\Stopwatch` that the stack calls, so a
//! test double can stand in for it as PHPUnit's mock does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/TraceableMiddleware.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use symfony_stopwatch::Stopwatch;

use super::{Middleware, MiddlewareInterface, StackInterface};
use crate::Envelope;
use crate::exception::{Result, thrown};

const STACK_MIDDLEWARE: &str = "Symfony\\Component\\Messenger\\Middleware\\StackMiddleware";

/// The `Stopwatch` methods that `TraceableStack` calls.
pub trait StopwatchInterface: Send + Sync {
    /// `start($name, $category)`.
    fn start(&self, name: &str, category: Option<&str>);

    /// `isStarted($name)`.
    fn is_started(&self, name: &str) -> bool;

    /// `stop($name)`.
    ///
    /// # Errors
    ///
    /// A `LogicException` when the event is not started.
    fn stop(&self, name: &str) -> Result<()>;
}

impl StopwatchInterface for Stopwatch {
    fn start(&self, name: &str, category: Option<&str>) {
        Self::start(self, name, category);
    }

    fn is_started(&self, name: &str) -> bool {
        Self::is_started(self, name)
    }

    fn stop(&self, name: &str) -> Result<()> {
        Self::stop(self, name)
            .map(|_| ())
            .map_err(|e| thrown("LogicException", e.message))
    }
}

/// `TraceableMiddleware`.
pub struct TraceableMiddleware {
    stopwatch: Arc<dyn StopwatchInterface>,
    bus_name: String,
    event_category: String,
}

impl fmt::Debug for TraceableMiddleware {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TraceableMiddleware")
            .field("bus_name", &self.bus_name)
            .field("event_category", &self.event_category)
            .finish_non_exhaustive()
    }
}

impl TraceableMiddleware {
    /// `new TraceableMiddleware($stopwatch, $busName, $eventCategory)`;
    /// the category is `messenger.middleware` when `None`.
    pub fn new(
        stopwatch: Arc<dyn StopwatchInterface>,
        bus_name: impl Into<String>,
        event_category: Option<&str>,
    ) -> Self {
        Self {
            stopwatch,
            bus_name: bus_name.into(),
            event_category: event_category.unwrap_or("messenger.middleware").to_owned(),
        }
    }
}

impl MiddlewareInterface for TraceableMiddleware {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Messenger\\Middleware\\TraceableMiddleware".to_owned()
    }

    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let stack = TraceableStack {
            stack: Inner::Borrowed(stack),
            stopwatch: Arc::clone(&self.stopwatch),
            bus_name: self.bus_name.clone(),
            event_category: self.event_category.clone(),
            current_event: Mutex::new(None),
        };

        let result = stack.next().handle(envelope, &stack);
        // finally { $stack->stop(); }: its exception wins
        stack.stop()?;
        result
    }
}

/// The stack a `TraceableStack` wraps: the one given to `handle()`, or
/// its own copy (`clone`).
enum Inner<'a> {
    Borrowed(&'a dyn StackInterface),
    Owned(Box<dyn StackInterface>),
}

impl Inner<'_> {
    fn get(&self) -> &dyn StackInterface {
        match self {
            Self::Borrowed(stack) => *stack,
            Self::Owned(stack) => stack.as_ref(),
        }
    }
}

/// `TraceableStack` (internal).
pub struct TraceableStack<'a> {
    stack: Inner<'a>,
    stopwatch: Arc<dyn StopwatchInterface>,
    bus_name: String,
    event_category: String,
    current_event: Mutex<Option<String>>,
}

impl fmt::Debug for TraceableStack<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TraceableStack")
            .field("bus_name", &self.bus_name)
            .finish_non_exhaustive()
    }
}

impl TraceableStack<'static> {
    /// `new TraceableStack($stack, $stopwatch, $busName, $eventCategory)`.
    pub fn new(
        stack: Box<dyn StackInterface>,
        stopwatch: Arc<dyn StopwatchInterface>,
        bus_name: impl Into<String>,
        event_category: impl Into<String>,
    ) -> Self {
        Self {
            stack: Inner::Owned(stack),
            stopwatch,
            bus_name: bus_name.into(),
            event_category: event_category.into(),
            current_event: Mutex::new(None),
        }
    }
}

impl TraceableStack<'_> {
    fn current_event(&self) -> MutexGuard<'_, Option<String>> {
        self.current_event
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Stops the current event when it is still started.
    fn stop_current(&self, current: Option<&str>) -> Result<()> {
        if let Some(current) = current
            && self.stopwatch.is_started(current)
        {
            self.stopwatch.stop(current)?;
        }
        Ok(())
    }

    /// The fallible `next()`: the error of the stopwatch.
    ///
    /// # Errors
    ///
    /// What the stopwatch throws.
    pub fn try_next(&self) -> Result<Middleware> {
        let current = self.current_event().clone();
        self.stop_current(current.as_deref())?;

        let next_middleware = self.stack.get().next();
        let event = if next_middleware.debug_type() == STACK_MIDDLEWARE {
            format!("Tail on \"{}\"", self.bus_name)
        } else {
            format!(
                "\"{}\" on \"{}\"",
                next_middleware.debug_type(),
                self.bus_name
            )
        };

        self.stopwatch.start(&event, Some(&self.event_category));
        *self.current_event() = Some(event);

        Ok(next_middleware)
    }

    /// `stop()`.
    ///
    /// # Errors
    ///
    /// What the stopwatch throws.
    pub fn stop(&self) -> Result<()> {
        let current = self.current_event().take();
        self.stop_current(current.as_deref())
    }
}

/// Throws the error of a stopwatch from `next()`, which cannot fail.
#[derive(Debug)]
struct ThrowingMiddleware(crate::exception::Throwable);

impl MiddlewareInterface for ThrowingMiddleware {
    fn handle(&self, _envelope: Envelope, _stack: &dyn StackInterface) -> Result<Envelope> {
        Err(Arc::clone(&self.0))
    }
}

impl StackInterface for TraceableStack<'_> {
    fn next(&self) -> Middleware {
        self.try_next()
            .unwrap_or_else(|e| Arc::new(ThrowingMiddleware(e)))
    }

    fn fork(&self) -> Box<dyn StackInterface> {
        Box::new(TraceableStack {
            stack: Inner::Owned(self.stack.get().fork()),
            stopwatch: Arc::clone(&self.stopwatch),
            bus_name: self.bus_name.clone(),
            event_category: self.event_category.clone(),
            current_event: Mutex::new(self.current_event().clone()),
        })
    }
}
