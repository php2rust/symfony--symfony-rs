//! Port of Symfony\Component\Messenger\Handler\BatchHandlerInterface.php
//! and BatchHandlerTrait.php: a handler that collects messages and
//! handles them together.
//!
//! [`BatchHandler`] is the trait's state and methods; the class that uses
//! the trait gives its `process()` as a closure.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Handler/BatchHandlerInterface.php Handler/BatchHandlerTrait.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Object, Value};
use symfony_clock::{Clock, SharedClock};

use super::acknowledger::{Acknowledger, acknowledger_of};
use super::handler_descriptor::{HandlerDescriptor, HandlerFn};
use crate::exception::{Result, thrown};

/// `BatchHandlerInterface`.
pub trait BatchHandlerInterface: std::any::Any + Send + Sync {
    /// `flush($force)`: flushes the pending jobs; without `force` only
    /// when the batch is full or idle.
    ///
    /// # Errors
    ///
    /// What `process()` threw.
    fn flush(&self, force: bool) -> Result<()>;

    /// `get_debug_type($this)`: the handler's class.
    fn debug_type(&self) -> String;
}

/// A job: a message and its acknowledger.
pub type Job = (Object, Arc<Acknowledger>);

/// `process(array $jobs)`: completes the jobs (acks or nacks each).
pub type BatchProcess = Box<dyn Fn(&[Job]) -> Result<()> + Send + Sync>;

struct State {
    jobs: Vec<Job>,
    last_message_at: Option<i64>,
    batch_clock: Option<SharedClock>,
}

/// `BatchHandlerTrait`.
pub struct BatchHandler {
    class: String,
    process: BatchProcess,
    batch_size: usize,
    idle_timeout: Option<i64>,
    should_flush: Option<ShouldFlush>,
    state: Mutex<State>,
}

/// A class's own `shouldFlush()`.
pub type ShouldFlush = Box<dyn Fn() -> bool + Send + Sync>;

impl fmt::Debug for BatchHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BatchHandler")
            .field("class", &self.class)
            .field("batch_size", &self.batch_size)
            .field("idle_timeout", &self.idle_timeout)
            .finish_non_exhaustive()
    }
}

impl BatchHandler {
    /// The trait in the class `class`, with its `process()`; the batch
    /// size is 10 and the idle timeout 1 second (`getBatchSize()`,
    /// `getIdleTimeout()`).
    pub fn new(class: impl Into<String>, process: BatchProcess) -> Self {
        Self {
            class: class.into(),
            process,
            batch_size: 10,
            idle_timeout: Some(1),
            should_flush: None,
            state: Mutex::new(State {
                jobs: Vec::new(),
                last_message_at: None,
                batch_clock: None,
            }),
        }
    }

    /// The same with another `getBatchSize()`.
    #[must_use]
    pub const fn with_batch_size(mut self, batch_size: usize) -> Self {
        self.batch_size = batch_size;
        self
    }

    /// The same with another `getIdleTimeout()`.
    #[must_use]
    pub const fn with_idle_timeout(mut self, idle_timeout: Option<i64>) -> Self {
        self.idle_timeout = idle_timeout;
        self
    }

    /// The same with the class's own `shouldFlush()`.
    #[must_use]
    pub fn with_should_flush(
        mut self,
        should_flush: impl Fn() -> bool + Send + Sync + 'static,
    ) -> Self {
        self.should_flush = Some(Box::new(should_flush));
        self
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `handle($message, $ack)`: the number of pending jobs when `ack` is
    /// given, else the result of handling the message at once.
    ///
    /// # Errors
    ///
    /// Without `ack`: the error the message was nacked with, or what
    /// `process()` threw.
    pub fn handle(&self, message: Object, ack: Option<Arc<Acknowledger>>) -> Result<Value> {
        let clock = {
            let mut state = self.lock();
            let clock = state
                .batch_clock
                .get_or_insert_with(|| {
                    ack.as_ref()
                        .map_or_else(Clock::get, |ack| Arc::clone(&ack.clock))
                })
                .clone();
            state.last_message_at = Some(clock.now().get_timestamp());
            clock
        };
        let Some(ack) = ack else {
            let ack = Arc::new(Acknowledger::new(self.class.clone(), None, Some(clock)));
            self.lock().jobs.push((message, Arc::clone(&ack)));
            self.flush(true)?;
            if let Some(error) = ack.get_error() {
                return Err(error);
            }
            return Ok(ack.get_result());
        };
        let count = {
            let mut state = self.lock();
            state.jobs.push((message, Arc::clone(&ack)));
            state.jobs.len()
        };
        if !self.should_flush() || ack.defer_flush() {
            return Ok(Value::Int(i64::try_from(count).unwrap_or(i64::MAX)));
        }
        self.flush(true)?;
        Ok(Value::Int(0))
    }

    /// The class's `__invoke(object $message, ?Acknowledger $ack = null)`,
    /// which calls `handle()`, as a handler closure.
    pub fn handler_fn(self: &Arc<Self>) -> HandlerFn {
        let this = Arc::clone(self);
        Arc::new(move |arguments: &[Value]| {
            let Some(Value::Object(message)) = arguments.first() else {
                return Err(thrown(
                    "TypeError",
                    format!(
                        "{}::__invoke(): Argument #1 ($message) must be of type object",
                        this.class
                    ),
                ));
            };
            let ack = arguments.get(1).and_then(acknowledger_of);
            this.handle(Arc::clone(message), ack)
        })
    }

    /// `new HandlerDescriptor($this, $options)`.
    pub fn descriptor(
        self: &Arc<Self>,
        options: php2rs_compatibility_tools::value::PhpArray,
    ) -> HandlerDescriptor {
        HandlerDescriptor::batch(
            Arc::clone(self) as Arc<dyn BatchHandlerInterface>,
            self.handler_fn(),
            options,
        )
    }

    /// `shouldFlush()`.
    fn should_flush(&self) -> bool {
        if let Some(should_flush) = &self.should_flush {
            return should_flush();
        }
        let state = self.lock();
        if self.batch_size <= state.jobs.len() {
            return true;
        }
        if let (Some(idle_timeout), Some(last_message_at)) =
            (self.idle_timeout, state.last_message_at)
        {
            let clock = state.batch_clock.clone().unwrap_or_else(Clock::get);
            drop(state);
            return clock.now().get_timestamp() - last_message_at >= idle_timeout;
        }
        false
    }
}

impl BatchHandlerInterface for BatchHandler {
    fn flush(&self, force: bool) -> Result<()> {
        if !force && !self.should_flush() {
            return Ok(());
        }
        let jobs = std::mem::take(&mut self.lock().jobs);
        if jobs.is_empty() {
            return Ok(());
        }
        if let Err(e) = (self.process)(&jobs) {
            for (_, ack) in &jobs {
                if !ack.is_acknowledged() {
                    // PHP lets a LogicException from nack() replace `$e`.
                    ack.nack(Arc::clone(&e))?;
                }
            }
            return Err(e);
        }
        Ok(())
    }

    fn debug_type(&self) -> String {
        self.class.clone()
    }
}
