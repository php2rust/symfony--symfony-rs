//! Port of Symfony\Component\Messenger\Execution: how the worker runs a
//! received message and when it acknowledges it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Execution/MessageExecutionCallback.php Execution/MessageExecutionStrategyInterface.php

mod deferred_batch_message_queue;
mod dispatch_task;
pub mod message;
pub mod parallel_execution_failure_sanitizer;
mod parallel_execution_strategy;
mod sync_message_execution_strategy;

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

pub use deferred_batch_message_queue::{
    BatchKey, DeferredBatchMessage, DeferredBatchMessageQueue, combine_acks,
};
pub use dispatch_task::{DispatchTask, TaskChannel, WorkerFactory, WorkerServices};
pub use parallel_execution_strategy::ParallelExecutionStrategy;
use php2rs_compatibility_tools::value::Key;
pub use sync_message_execution_strategy::SyncMessageExecutionStrategy;
pub(crate) use sync_message_execution_strategy::fail_last_handled;

use crate::Envelope;
use crate::exception::{Result, Throwable, WrappedList};

/// The `bool &$acked` that the callbacks share: set once a batch gave the
/// message its outcome.
pub type Acked = Arc<AtomicBool>;

/// An acknowledgement: transport name, envelope and failure.
pub type AckEntry = (String, Envelope, Option<Throwable>);

/// The batch of one message as `combineAcks()` keeps it: the envelope and
/// the acks received so far.
pub type Batch = Option<(Envelope, Vec<AckEntry>)>;

/// `$combine`: joins the acks of a message's batch handlers; `None` while
/// some are pending.
pub type Combine = Arc<dyn Fn(Vec<AckEntry>) -> Option<AckEntry> + Send + Sync>;

/// `\Closure(Envelope, string, bool &$acked, ?\Throwable)`.
pub type OnHandledFn =
    Arc<dyn Fn(Envelope, &str, &Acked, Option<Throwable>) -> Result<()> + Send + Sync>;

/// `\Closure(string $transportName, Envelope, ?\Throwable, ?\Closure $combine)`.
pub type OnAcknowledgeFn =
    Arc<dyn Fn(String, Envelope, Option<Throwable>, Option<Combine>) + Send + Sync>;

/// `bool|float $force`: `false`/`true`, or the idle time (seconds) after
/// which a deferred batch is flushed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Force {
    Bool(bool),
    After(f64),
}

impl Force {
    /// `true === $force || !\is_bool($force)`: what `FlushBatchHandlersStamp`
    /// gets.
    pub const fn flush_stamp_force(self) -> bool {
        !matches!(self, Self::Bool(false))
    }
}

/// `MessageExecutionCallback`.
#[derive(Clone)]
pub struct MessageExecutionCallback {
    on_handled: OnHandledFn,
    on_acknowledge: OnAcknowledgeFn,
}

impl MessageExecutionCallback {
    /// `new MessageExecutionCallback($onHandled, $onAcknowledge)`.
    pub fn new(on_handled: OnHandledFn, on_acknowledge: OnAcknowledgeFn) -> Self {
        Self {
            on_handled,
            on_acknowledge,
        }
    }

    /// `__invoke($envelope, $transportName, $acked, $e)`.
    ///
    /// # Errors
    ///
    /// What the callback throws.
    pub fn call(
        &self,
        envelope: Envelope,
        transport_name: &str,
        acked: &Acked,
        e: Option<Throwable>,
    ) -> Result<()> {
        (self.on_handled)(envelope, transport_name, acked, e)
    }

    /// `acknowledge($transportName, $envelope, $e, $combine)`.
    pub fn acknowledge(
        &self,
        transport_name: String,
        envelope: Envelope,
        e: Option<Throwable>,
        combine: Option<Combine>,
    ) {
        (self.on_acknowledge)(transport_name, envelope, e, combine);
    }
}

/// The `callable $onHandled` of a strategy: a [`MessageExecutionCallback`]
/// or any other callable.
#[derive(Clone)]
pub enum OnHandled {
    Callback(MessageExecutionCallback),
    Callable(OnHandledFn),
}

impl OnHandled {
    /// `$onHandled(...)`.
    ///
    /// # Errors
    ///
    /// What the callable throws.
    pub fn call(
        &self,
        envelope: Envelope,
        transport_name: &str,
        acked: &Acked,
        e: Option<Throwable>,
    ) -> Result<()> {
        match self {
            Self::Callback(callback) => callback.call(envelope, transport_name, acked, e),
            Self::Callable(callable) => callable(envelope, transport_name, acked, e),
        }
    }

    /// `$onHandled->acknowledge(...)` when it is a callback.
    fn acknowledge_fn(&self) -> Option<OnAcknowledgeFn> {
        match self {
            Self::Callback(callback) => Some(Arc::clone(&callback.on_acknowledge)),
            Self::Callable(_) => None,
        }
    }
}

/// `MessageExecutionStrategyInterface`.
pub trait MessageExecutionStrategyInterface: Send + Sync {
    /// `execute($envelope, $transportName, $onHandled)`.
    ///
    /// # Errors
    ///
    /// What `$onHandled` throws.
    fn execute(
        &self,
        envelope: Envelope,
        transport_name: &str,
        on_handled: &OnHandled,
    ) -> Result<()>;

    /// `shouldPauseConsumption()`.
    fn should_pause_consumption(&self) -> bool;

    /// `wait($onHandled, $timeout)`: `timeout` is the number of seconds to
    /// wait at most for a message to be handled, or `None` to wait until one
    /// is.
    ///
    /// # Errors
    ///
    /// What `$onHandled` throws.
    fn wait(&self, on_handled: &OnHandled, timeout: Option<f64>) -> Result<bool>;

    /// `flush($onHandled, $force)`.
    ///
    /// # Errors
    ///
    /// What `$onHandled` throws.
    fn flush(&self, on_handled: &OnHandled, force: Force) -> Result<bool>;

    /// `shutdown()`.
    fn shutdown(&self);
}

/// A key of `getWrappedExceptions()` as the handler name it stands for.
pub(crate) fn key_name(key: &Key) -> String {
    match key {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
    }
}

/// `$exceptions[$key] = $e`.
pub(crate) fn wrapped_set(list: &mut WrappedList, key: Key, e: Throwable) {
    match list.iter_mut().find(|(k, _)| *k == key) {
        Some(entry) => entry.1 = e,
        None => list.push((key, e)),
    }
}

/// `$exceptions[] = $e`.
pub(crate) fn wrapped_push(list: &mut WrappedList, e: Throwable) {
    let next = list
        .iter()
        .filter_map(|(k, _)| match k {
            Key::Int(i) => Some(i.saturating_add(1)),
            Key::Str(_) => None,
        })
        .max()
        .unwrap_or(0)
        .max(0);
    list.push((Key::Int(next), e));
}

/// `$exceptions += $other`.
pub(crate) fn wrapped_union(list: &mut WrappedList, other: WrappedList) {
    for (key, e) in other {
        if !list.iter().any(|(k, _)| *k == key) {
            list.push((key, e));
        }
    }
}
