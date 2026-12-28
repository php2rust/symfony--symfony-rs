//! Port of Symfony\Component\Messenger\Execution\SyncMessageExecutionStrategy.php:
//! dispatches each message at once and acknowledges it when its handlers
//! (and batch handlers) are done.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Execution/SyncMessageExecutionStrategy.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::Key;

use super::{
    AckEntry, Acked, Batch, Combine, Force, MessageExecutionStrategyInterface, OnAcknowledgeFn,
    OnHandled, combine_acks, wrapped_union,
};
use crate::Envelope;
use crate::exception::{
    ExceptionClass, HandlerFailedException, MessengerException, Result, Throwable,
    WrappedExceptions, WrappedList, downcast,
};
use crate::handler::handler_descriptor::HandlerDescriptor;
use crate::message_bus::MessageBusInterface;
use crate::stamp::{
    AckStamp, FlushBatchHandlersStamp, HandledStamp, NoAutoAckStamp, Stamp, stamp, stamp_as,
};

/// An ack held while a dispatch runs.
type HeldAck = (
    String,
    Envelope,
    Option<Throwable>,
    Combine,
    OnAcknowledgeFn,
);

/// The `$acks` that the ack closure collects while the bus dispatches.
type DispatchAcks = Arc<Mutex<Vec<(Envelope, Option<Throwable>)>>>;

/// `$this->heldAcks`: `None` outside a dispatch.
type HeldAcks = Arc<Mutex<Option<Vec<HeldAck>>>>;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `SyncMessageExecutionStrategy`.
pub struct SyncMessageExecutionStrategy {
    bus: Arc<dyn MessageBusInterface>,
    on_acknowledge: OnAcknowledgeFn,
    held_acks: HeldAcks,
}

impl SyncMessageExecutionStrategy {
    /// `new SyncMessageExecutionStrategy($bus, $onAcknowledge)`.
    pub fn new(bus: Arc<dyn MessageBusInterface>, on_acknowledge: OnAcknowledgeFn) -> Self {
        Self {
            bus,
            on_acknowledge,
            held_acks: Arc::new(Mutex::new(None)),
        }
    }

    /// `flushBatchHandlers($e, $acks)`: flushes the batch handlers of a
    /// message whose dispatch failed, and joins what they report to the
    /// failure.
    fn flush_batch_handlers(
        &self,
        e: &HandlerFailedException,
        acks: &Mutex<Vec<(Envelope, Option<Throwable>)>>,
    ) -> HandlerFailedException {
        *lock(&self.held_acks) = Some(Vec::new());
        let flush_error = self
            .bus
            .dispatch(
                e.get_envelope()
                    .without_all(AckStamp::CLASS)
                    .with_stamp(FlushBatchHandlersStamp::new(true))
                    .into_object(),
                Vec::new(),
            )
            .err();
        self.release_held_acks(flush_error.is_some());
        join_batch_outcomes(e, flush_error, std::mem::take(&mut *lock(acks)))
    }

    /// `releaseHeldAcks($dispatchFailed)`: passes on the acks held during
    /// a dispatch; when it failed, the batch that was flushed during it
    /// may have been undone, so its acks become failures.
    fn release_held_acks(&self, dispatch_failed: bool) {
        let acks = lock(&self.held_acks).take().unwrap_or_default();
        for (transport_name, envelope, e, combine, on_acknowledge) in acks {
            let (envelope, e) = if dispatch_failed && e.is_none() {
                fail_last_handled(envelope)
            } else {
                (envelope, e)
            };
            on_acknowledge(transport_name, envelope, e, Some(combine));
        }
    }
}

/// Joins what the batch handlers of a message reported during their flush to
/// the failure of the message.
pub(super) fn join_batch_outcomes(
    e: &HandlerFailedException,
    flush_error: Option<Throwable>,
    mut acks: Vec<(Envelope, Option<Throwable>)>,
) -> HandlerFailedException {
    let envelope = e.get_envelope();
    let mut exceptions: WrappedList = e.exceptions().to_vec();
    if let Some(flush_error) = flush_error {
        // the failed flush may have undone what the batch did, so a retry runs it again
        acks.clear();
        let flush_exceptions = match downcast::<HandlerFailedException>(&flush_error) {
            Some(failed) => failed.exceptions().to_vec(),
            None => vec![(Key::Int(0), flush_error)],
        };
        wrapped_union(&mut exceptions, flush_exceptions);
    }

    let pending: Vec<String> = envelope
        .all_of(NoAutoAckStamp::CLASS)
        .iter()
        .filter_map(|stamp| stamp_as::<NoAutoAckStamp>(stamp))
        .map(|stamp| stamp.get_handler_descriptor().get_name())
        .collect();
    let mut stamps: Vec<_> = envelope
        .all_of(HandledStamp::CLASS)
        .iter()
        .filter(|stamp| {
            stamp_as::<HandledStamp>(stamp)
                .is_none_or(|handled| !pending.iter().any(|p| p == handled.get_handler_name()))
        })
        .cloned()
        .collect();
    for (ack_envelope, ack_error) in acks {
        match ack_error {
            None => stamps.extend(ack_envelope.last(HandledStamp::CLASS)),
            Some(ack_error) => {
                if let Some(failed) = downcast::<HandlerFailedException>(&ack_error) {
                    wrapped_union(&mut exceptions, failed.exceptions().to_vec());
                }
            }
        }
    }

    HandlerFailedException::new(
        envelope.without_all(HandledStamp::CLASS).with(stamps),
        exceptions,
    )
}

/// The envelope without its last `HandledStamp`, and a failure of that
/// handler: "The batch of "%s" was flushed during the dispatch of another
/// message, and that dispatch failed.". Without a `HandledStamp`, the
/// envelope as it is and no failure.
pub(crate) fn fail_last_handled(envelope: Envelope) -> (Envelope, Option<Throwable>) {
    let Some(stamp) = envelope.last(HandledStamp::CLASS) else {
        return (envelope, None);
    };
    let Some(handler_name) =
        stamp_as::<HandledStamp>(&stamp).map(|h| h.get_handler_name().to_owned())
    else {
        return (envelope, None);
    };
    let mut stamps = envelope.all_of(HandledStamp::CLASS).to_vec();
    stamps.pop();
    let envelope = envelope.without_all(HandledStamp::CLASS).with(stamps);
    let e = MessengerException::new(
        ExceptionClass::Runtime,
        format!(
            "The batch of \"{handler_name}\" was flushed during the dispatch of another message, and that dispatch failed."
        ),
    )
    .into_throwable();
    let failed = HandlerFailedException::new(envelope.clone(), vec![(Key::from(handler_name), e)]);
    (envelope, Some(failed.into_throwable()))
}

impl MessageExecutionStrategyInterface for SyncMessageExecutionStrategy {
    #[expect(clippy::too_many_lines, reason = "one upstream method")]
    fn execute(
        &self,
        envelope: Envelope,
        transport_name: &str,
        on_handled: &OnHandled,
    ) -> Result<()> {
        let on_acknowledge = on_handled
            .acknowledge_fn()
            .unwrap_or_else(|| Arc::clone(&self.on_acknowledge));
        let acked: Acked = Arc::new(AtomicBool::new(false));
        let acks: DispatchAcks = Arc::default();
        let dispatching = Arc::new(AtomicBool::new(true));
        let batch: Arc<Mutex<Batch>> = Arc::default();

        let combine: Combine = {
            let batch = Arc::clone(&batch);
            let acked = Arc::clone(&acked);
            Arc::new(move |acks: Vec<AckEntry>| {
                let ack = combine_acks(&mut lock(&batch), acks);
                if ack.is_some() {
                    acked.store(true, Ordering::SeqCst);
                }
                ack
            })
        };

        let ack = {
            let acks = Arc::clone(&acks);
            let dispatching = Arc::clone(&dispatching);
            let combine = Arc::clone(&combine);
            let transport_name = transport_name.to_owned();
            let on_acknowledge = Arc::clone(&on_acknowledge);
            let held_acks = Arc::clone(&self.held_acks);
            move |handled_envelope: Envelope, handled_error: Option<Throwable>| -> Result<()> {
                if dispatching.load(Ordering::SeqCst) {
                    lock(&acks).push((handled_envelope, handled_error));
                    return Ok(());
                }
                let mut held = lock(&held_acks);
                if let Some(held) = held.as_mut() {
                    held.push((
                        transport_name.clone(),
                        handled_envelope,
                        handled_error,
                        Arc::clone(&combine),
                        Arc::clone(&on_acknowledge),
                    ));
                } else {
                    drop(held);
                    on_acknowledge(
                        transport_name.clone(),
                        handled_envelope,
                        handled_error,
                        Some(Arc::clone(&combine)),
                    );
                }
                Ok(())
            }
        };

        let flushes: Arc<Mutex<Vec<Stamp>>> = Arc::default();
        let defer_flush = {
            let flushes = Arc::clone(&flushes);
            move |handler_descriptor: &HandlerDescriptor| {
                lock(&flushes).push(stamp(NoAutoAckStamp::new(handler_descriptor.clone())));
            }
        };

        *lock(&self.held_acks) = Some(Vec::new());
        let dispatched = self.bus.dispatch(
            envelope
                .with_stamp(AckStamp::new(ack).with_defer_flush(defer_flush))
                .into_object(),
            Vec::new(),
        );
        let envelope = match dispatched {
            Ok(envelope) => envelope,
            Err(e) => {
                self.release_held_acks(true);
                let e = match downcast::<HandlerFailedException>(&e) {
                    Some(failed) if failed.get_envelope().last(NoAutoAckStamp::CLASS).is_some() => {
                        lock(&acks).clear();
                        self.flush_batch_handlers(failed, &acks).into_throwable()
                    }
                    _ => e,
                };
                // when the bus throws, its exception wins over the acks sent during the dispatch
                dispatching.store(false, Ordering::SeqCst);
                lock(&acks).clear();
                return on_handled.call(envelope, transport_name, &acked, Some(e));
            }
        };

        self.release_held_acks(false);
        dispatching.store(false, Ordering::SeqCst);

        let received = std::mem::take(&mut *lock(&acks));
        if !received.is_empty() || envelope.last(NoAutoAckStamp::CLASS).is_some() {
            *lock(&batch) = Some((envelope.without_all(AckStamp::CLASS), Vec::new()));
            let entries = received
                .into_iter()
                .map(|(ack_envelope, e)| (transport_name.to_owned(), ack_envelope, e))
                .collect();
            if let Some((name, batch_envelope, e)) = combine(entries) {
                on_acknowledge(name, batch_envelope, e, None);
            }
        }

        let flushes = std::mem::take(&mut *lock(&flushes));
        if !flushes.is_empty() {
            *lock(&self.held_acks) = Some(Vec::new());
            let flush_result = self.bus.dispatch(
                envelope
                    .without_all(AckStamp::CLASS)
                    .without_all(NoAutoAckStamp::CLASS)
                    .with_stamp(FlushBatchHandlersStamp::new(true))
                    .with(flushes)
                    .into_object(),
                Vec::new(),
            );
            // the messages that the batch didn't settle wait for the next flush of the worker
            self.release_held_acks(flush_result.is_err());
        }

        on_handled.call(envelope, transport_name, &acked, None)
    }

    fn should_pause_consumption(&self) -> bool {
        false
    }

    fn wait(&self, _on_handled: &OnHandled, _timeout: Option<f64>) -> Result<bool> {
        Ok(false)
    }

    fn flush(&self, _on_handled: &OnHandled, _force: Force) -> Result<bool> {
        Ok(false)
    }

    fn shutdown(&self) {}
}
