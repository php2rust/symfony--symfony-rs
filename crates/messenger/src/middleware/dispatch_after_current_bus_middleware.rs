//! Port of Symfony\Component\Messenger\Middleware\DispatchAfterCurrentBusMiddleware.php:
//! a message dispatched with `DispatchAfterCurrentBusStamp` from inside a
//! handler waits until the outer dispatch has finished.
//!
//! PHP keeps the stack object of the waiting dispatch; here the queue
//! keeps a fork of it, which no one else moves on.
//!
//! While an inbox records the current message, a message sent only to
//! outboxes is dispatched at once: the outbox forwards it after the
//! transaction is committed. Any other message is refused, because the
//! inbox commits its record before such a message is dispatched: when that
//! dispatch fails, a retry skips the handlers and the message is lost.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/DispatchAfterCurrentBusMiddleware.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::{InboxMiddleware, MiddlewareInterface, StackInterface};
use crate::Envelope;
use crate::exception::{
    DelayedMessageHandlingException, ExceptionClass, HandlerFailedException, MessengerException,
    Result, Throwable, WrappedExceptions as _, downcast,
};
use crate::stamp::{DispatchAfterCurrentBusStamp, HandledStamp};
use crate::transport::sender::SendersLocatorInterface;

/// `QueuedEnvelope`.
struct QueuedEnvelope {
    envelope: Envelope,
    stack: Box<dyn StackInterface>,
}

#[derive(Default)]
struct State {
    queue: Vec<QueuedEnvelope>,
    is_root_dispatch_call_running: bool,
    /// The name of the transport whose inbox records the message of the
    /// root dispatch.
    inbox_transport_name: Option<String>,
}

/// `DispatchAfterCurrentBusMiddleware`.
#[derive(Default)]
pub struct DispatchAfterCurrentBusMiddleware {
    state: Mutex<State>,
    senders_locator: Option<Arc<dyn SendersLocatorInterface>>,
    inbox_middleware: Option<Arc<InboxMiddleware>>,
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

    /// `new DispatchAfterCurrentBusMiddleware($sendersLocator,
    /// $inboxMiddleware)`.
    pub fn with_inbox(
        senders_locator: Option<Arc<dyn SendersLocatorInterface>>,
        inbox_middleware: Option<Arc<InboxMiddleware>>,
    ) -> Self {
        Self {
            state: Mutex::default(),
            senders_locator,
            inbox_middleware,
        }
    }

    /// `isSentToOutboxesOnly($envelope)`.
    fn is_sent_to_outboxes_only(&self, envelope: &Envelope) -> Result<bool> {
        let Some(locator) = &self.senders_locator else {
            return Ok(false);
        };
        let senders = locator.get_senders(envelope)?;
        Ok(!senders.is_empty()
            && senders
                .iter()
                .all(|(_, sender)| sender.as_outbox_sender().is_some()))
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The root dispatch failed: drop the queue.
    fn root_failed(&self, exception: Throwable, envelope: &Envelope) -> Throwable {
        let has_dropped_messages = {
            let mut state = self.lock();
            let dropped = !state.queue.is_empty();
            state.queue.clear();
            state.is_root_dispatch_call_running = false;
            state.inbox_transport_name = None;
            dropped
        };
        if has_dropped_messages {
            without_new_handled_stamps(exception, envelope)
        } else {
            exception
        }
    }
}

/// `withoutNewHandledStamps($e, $envelope)`: a retry must run again the
/// handlers that queued the dropped messages, but not the ones that
/// succeeded in earlier attempts.
fn without_new_handled_stamps(exception: Throwable, envelope: &Envelope) -> Throwable {
    let Some(failed) = downcast::<HandlerFailedException>(&exception) else {
        return exception;
    };
    HandlerFailedException::new(
        failed
            .get_envelope()
            .without_all(HandledStamp::CLASS)
            .with(envelope.all_of(HandledStamp::CLASS).iter().cloned()),
        failed.get_wrapped_exceptions(None, false),
    )
    .into_throwable()
}

impl MiddlewareInterface for DispatchAfterCurrentBusMiddleware {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Messenger\\Middleware\\DispatchAfterCurrentBusMiddleware".to_owned()
    }

    fn handle(&self, mut envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        if envelope.last(DispatchAfterCurrentBusStamp::CLASS).is_some() {
            let mut state = self.lock();
            if state.is_root_dispatch_call_running && state.inbox_transport_name.is_none() {
                state.queue.push(QueuedEnvelope {
                    envelope: envelope.without_all(DispatchAfterCurrentBusStamp::CLASS),
                    stack: stack.fork(),
                });
                return Ok(envelope);
            }
            let inbox_transport_name = state
                .inbox_transport_name
                .clone()
                .filter(|_| state.is_root_dispatch_call_running);
            drop(state);
            if let Some(name) = inbox_transport_name
                && !self.is_sent_to_outboxes_only(&envelope)?
            {
                return Err(MessengerException::new(
                    ExceptionClass::Logic,
                    format!(
                        "Cannot dispatch message \"{}\" after the current message. The inbox of the \"{name}\" transport records the current message in a database transaction. A message dispatched after that transaction would be lost if its dispatch failed. Send that message to a transport that has an outbox. Or dispatch the message without \"{}\", to handle it in the same transaction.",
                        envelope.message_class(),
                        DispatchAfterCurrentBusStamp::CLASS
                    ),
                )
                .into());
            }
            envelope = envelope.without_all(DispatchAfterCurrentBusStamp::CLASS);
        }

        let running = self.lock().is_root_dispatch_call_running;
        if running {
            // A call to MessageBusInterface::dispatch() was made from inside the main bus handling,
            // but the message does not have the stamp. So, process it like normal.
            let queue_length_before = self.lock().queue.len();
            return stack.next().handle(envelope.clone(), stack).map_err(|e| {
                // drop the messages queued by the failed dispatch, they were likely dependent on it
                let mut state = self.lock();
                let has_dropped_messages = state.queue.len() > queue_length_before;
                state.queue.truncate(queue_length_before);
                drop(state);

                if has_dropped_messages {
                    without_new_handled_stamps(e, &envelope)
                } else {
                    e
                }
            });
        }

        // First time we get here, mark as inside a "root dispatch" call:
        let inbox_transport_name = self
            .inbox_middleware
            .as_ref()
            .and_then(|middleware| middleware.get_consumer(&envelope));
        {
            let mut state = self.lock();
            state.is_root_dispatch_call_running = true;
            state.inbox_transport_name = inbox_transport_name;
        }
        // Execute the whole middleware stack & message handling for main dispatch:
        let returned_envelope = match stack.next().handle(envelope.clone(), stack) {
            Ok(envelope) => envelope,
            Err(exception) => return Err(self.root_failed(exception, &envelope)),
        };

        self.lock().inbox_transport_name = None;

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
