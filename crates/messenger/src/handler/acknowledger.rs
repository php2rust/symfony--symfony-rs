//! Port of Symfony\Component\Messenger\Handler\Acknowledger.php: how a
//! batch handler acks or nacks one message.
//!
//! PHP's `__destruct()` throws when the batch handler never called the
//! acknowledger; Rust's `Drop` cannot throw, so the owner calls
//! [`Acknowledger::destruct`] where PHP would let the object go.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Handler/Acknowledger.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_clock::{Clock, SharedClock};

use crate::exception::{ExceptionClass, MessengerException, Result, Throwable};

/// `\Closure(?\Throwable $e, mixed $result): void`. It may throw; the
/// acknowledger then stays unacknowledged, and a nack may follow an ack
/// that threw.
pub type AckFn = Box<dyn FnMut(Option<Throwable>, Value) -> Result<()> + Send>;

/// `null` (not called), `false` (acked) or the error (nacked).
#[derive(Debug, Clone, Default)]
enum Outcome {
    #[default]
    Pending,
    Acked,
    Nacked(Throwable),
}

/// `\Closure(): bool`: asks to flush the batch handler in a dispatch of its
/// own; `false` when it should flush the batch now.
pub type AckDeferFlushFn = Box<dyn Fn() -> bool + Send + Sync>;

struct State {
    ack: Option<AckFn>,
    error: Outcome,
    result: Value,
}

/// `Acknowledger`.
pub struct Acknowledger {
    pub clock: SharedClock,
    handler_class: String,
    defer_flush: Option<AckDeferFlushFn>,
    state: Mutex<State>,
}

impl fmt::Debug for Acknowledger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Acknowledger")
            .field("handler_class", &self.handler_class)
            .finish_non_exhaustive()
    }
}

impl Acknowledger {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Handler\\Acknowledger";

    /// `new Acknowledger($handlerClass, $ack, $clock)`.
    pub fn new(
        handler_class: impl Into<String>,
        ack: Option<AckFn>,
        clock: Option<SharedClock>,
    ) -> Self {
        Self {
            clock: clock.unwrap_or_else(Clock::get),
            handler_class: handler_class.into(),
            defer_flush: None,
            state: Mutex::new(State {
                ack: Some(ack.unwrap_or_else(|| Box::new(|_, _| Ok(())))),
                error: Outcome::Pending,
                result: Value::Null,
            }),
        }
    }

    /// The same with `$deferFlush`.
    #[must_use]
    pub fn with_defer_flush(mut self, defer_flush: AckDeferFlushFn) -> Self {
        self.defer_flush = Some(defer_flush);
        self
    }

    /// `deferFlush()`: asks to flush the batch handler in a dispatch of
    /// its own, right after the dispatch of the message. A batch handler
    /// can call it when its batch is full, so that the batch does not
    /// depend on the dispatch of the message that filled it.
    pub fn defer_flush(&self) -> bool {
        self.defer_flush
            .as_ref()
            .is_some_and(|defer_flush| defer_flush())
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `ack($result)`.
    ///
    /// # Errors
    ///
    /// A `LogicException` when called twice.
    pub fn ack(&self, result: Value) -> Result<()> {
        self.do_ack(None, result)
    }

    /// `nack($error)`.
    ///
    /// # Errors
    ///
    /// A `LogicException` when called twice.
    pub fn nack(&self, error: Throwable) -> Result<()> {
        self.do_ack(Some(error), Value::Null)
    }

    /// `getError()`.
    pub fn get_error(&self) -> Option<Throwable> {
        match &self.lock().error {
            Outcome::Nacked(error) => Some(Arc::clone(error)),
            _ => None,
        }
    }

    /// `getResult()`.
    pub fn get_result(&self) -> Value {
        self.lock().result.clone()
    }

    /// `isAcknowledged()`.
    pub fn is_acknowledged(&self) -> bool {
        self.lock().ack.is_none()
    }

    /// `__destruct()`: a `LogicException` when the batch handler never
    /// called the acknowledger.
    ///
    /// # Errors
    ///
    /// That exception.
    pub fn destruct(&self) -> Result<()> {
        if self.is_acknowledged() {
            return Ok(());
        }
        Err(MessengerException::new(
            ExceptionClass::Logic,
            format!(
                "The acknowledger was not called by the \"{}\" batch handler.",
                self.handler_class
            ),
        )
        .into())
    }

    fn do_ack(&self, e: Option<Throwable>, result: Value) -> Result<()> {
        let mut ack = {
            let mut state = self.lock();
            let twice = match (&state.error, &e) {
                (Outcome::Pending, _) | (Outcome::Acked, Some(_)) => false,
                (Outcome::Acked, None) | (Outcome::Nacked(_), _) => true,
            };
            let Some(ack) = state.ack.take().filter(|_| !twice) else {
                return Err(MessengerException::new(
                    ExceptionClass::Logic,
                    format!(
                        "The acknowledger cannot be called twice by the \"{}\" batch handler.",
                        self.handler_class
                    ),
                )
                .into());
            };
            state.error = e
                .as_ref()
                .map_or(Outcome::Acked, |e| Outcome::Nacked(Arc::clone(e)));
            state.result = result.clone();
            ack
        };
        // PHP clears `$this->ack` only after the closure returned.
        let outcome = ack(e, result);
        if outcome.is_err() {
            self.lock().ack = Some(ack);
        }
        outcome
    }
}

impl PhpObject for Acknowledger {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The acknowledger a handler received as an argument.
pub fn acknowledger_of(value: &Value) -> Option<Arc<Acknowledger>> {
    match value {
        Value::Object(object) => {
            let any: Arc<dyn std::any::Any + Send + Sync> =
                Arc::clone(object) as Arc<dyn PhpObject>;
            any.downcast::<Acknowledger>().ok()
        }
        _ => None,
    }
}
