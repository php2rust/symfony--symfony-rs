//! Port of Symfony\Component\Messenger\Middleware\DispatchAfterCurrentBusMiddleware.php:
//! a message dispatched with `DispatchAfterCurrentBusStamp` from inside a
//! handler waits until the outer dispatch has finished.
//!
//! PHP keeps the stack object of the waiting dispatch; here the queue
//! keeps a fork of it, which no one else moves on.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/DispatchAfterCurrentBusMiddleware.php

use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::{MiddlewareInterface, StackInterface};
use crate::Envelope;
use crate::exception::{
    DelayedMessageHandlingException, HandlerFailedException, Result, Throwable, downcast,
};
use crate::stamp::{DispatchAfterCurrentBusStamp, HandledStamp};

/// `QueuedEnvelope`.
struct QueuedEnvelope {
    envelope: Envelope,
    stack: Box<dyn StackInterface>,
}

#[derive(Default)]
struct State {
    queue: Vec<QueuedEnvelope>,
    is_root_dispatch_call_running: bool,
}

/// `DispatchAfterCurrentBusMiddleware`.
#[derive(Default)]
pub struct DispatchAfterCurrentBusMiddleware {
    state: Mutex<State>,
}

impl fmt::Debug for DispatchAfterCurrentBusMiddleware {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DispatchAfterCurrentBusMiddleware")
            .finish_non_exhaustive()
    }
}

impl DispatchAfterCurrentBusMiddleware {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The root dispatch failed: drop the queue.
    fn root_failed(&self, exception: Throwable) -> Throwable {
        let has_dropped_messages = {
            let mut state = self.lock();
            let dropped = !state.queue.is_empty();
            state.queue.clear();
            state.is_root_dispatch_call_running = false;
            dropped
        };
        if has_dropped_messages && let Some(failed) = downcast::<HandlerFailedException>(&exception)
        {
            // a retry must run again the handlers that succeeded, so that they dispatch the dropped messages again
            use crate::exception::WrappedExceptions;
            return HandlerFailedException::new(
                failed.get_envelope().without_all(HandledStamp::CLASS),
                failed.get_wrapped_exceptions(None, false),
            )
            .into_throwable();
        }
        exception
    }
}

impl MiddlewareInterface for DispatchAfterCurrentBusMiddleware {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Messenger\\Middleware\\DispatchAfterCurrentBusMiddleware".to_owned()
    }

    fn handle(&self, mut envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        if envelope.last(DispatchAfterCurrentBusStamp::CLASS).is_some() {
            let mut state = self.lock();
            if state.is_root_dispatch_call_running {
                state.queue.push(QueuedEnvelope {
                    envelope: envelope.without_all(DispatchAfterCurrentBusStamp::CLASS),
                    stack: stack.fork(),
                });
                return Ok(envelope);
            }
            drop(state);
            envelope = envelope.without_all(DispatchAfterCurrentBusStamp::CLASS);
        }

        let running = self.lock().is_root_dispatch_call_running;
        if running {
            // A call to MessageBusInterface::dispatch() was made from inside the main bus handling,
            // but the message does not have the stamp. So, process it like normal.
            let queue_length_before = self.lock().queue.len();
            return stack.next().handle(envelope, stack).inspect_err(|_| {
                // drop the messages queued by the failed dispatch, they were likely dependent on it
                self.lock().queue.truncate(queue_length_before);
            });
        }

        // First time we get here, mark as inside a "root dispatch" call:
        self.lock().is_root_dispatch_call_running = true;
        // Execute the whole middleware stack & message handling for main dispatch:
        let returned_envelope = match stack.next().handle(envelope, stack) {
            Ok(envelope) => envelope,
            Err(exception) => return Err(self.root_failed(exception)),
        };

        // "Root dispatch" call is finished, dispatch stored messages.
        let mut exceptions = Vec::new();
        loop {
            let (item, queue_length_before) = {
                let mut state = self.lock();
                if state.queue.is_empty() {
                    break;
                }
                let item = state.queue.remove(0);
                // Save how many messages are left in queue before handling the message
                (item, state.queue.len())
            };
            // Execute the stored messages
            if let Err(exception) = item.stack.next().handle(item.envelope, &*item.stack) {
                // Gather all exceptions
                exceptions.push(exception);
                // Restore queue to previous state
                self.lock().queue.truncate(queue_length_before);
            }
        }
        self.lock().is_root_dispatch_call_running = false;

        if !exceptions.is_empty() {
            return Err(DelayedMessageHandlingException::from_list(
                exceptions,
                Some(returned_envelope),
            )
            .into_throwable());
        }
        Ok(returned_envelope)
    }
}
