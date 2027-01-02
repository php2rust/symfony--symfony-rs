//! Port of Symfony\Component\Messenger\Execution\DispatchTask.php: what a
//! worker of the [`ParallelExecutionStrategy`](super::ParallelExecutionStrategy)
//! runs.
//!
//! PHP's task runs in a process of its own, which boots the application
//! from its console entry point. Here it runs in a thread, and a
//! [`WorkerFactory`] gives it the services of an application of its own.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Execution/DispatchTask.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::clock;
use symfony_dependency_injection::services_resetter::ServicesResetterInterface;

use super::message::{
    DeferredEnvelopeMessage, DispatchEnvelopeMessage, HandledEnvelopeMessage, WorkerRequest,
    WorkerResponse,
};
use super::parallel_execution_failure_sanitizer::{decorate_failed_envelope, sanitize_error};
use super::sync_message_execution_strategy::join_batch_outcomes;
use super::{
    AckEntry, Acked, Batch, BatchKey, Combine, DeferredBatchMessageQueue, Force, combine_acks,
    fail_last_handled, key_name,
};
use crate::Envelope;
use crate::event_listener::resident_memory;
use crate::exception::{
    DelayedMessageHandlingException, HandlerFailedException, Result, Throwable, WrappedExceptions,
    downcast, envelope_of, thrown,
};
use crate::handler::handler_descriptor::HandlerDescriptor;
use crate::message_bus::MessageBusInterface;
use crate::stamp::{
    AckStamp, FlushBatchHandlersStamp, HandledStamp, NON_SENDABLE_STAMP_INTERFACE, NoAutoAckStamp,
    Stamp, TrustStamp, stamp, stamp_as,
};

/// The services of the application that a worker boots.
#[derive(Clone)]
pub struct WorkerServices {
    /// `messenger.routable_message_bus`.
    pub bus: Arc<dyn MessageBusInterface>,
    /// `services_resetter`.
    pub services_resetter: Option<Arc<dyn ServicesResetterInterface>>,
}

/// Boots the application of a worker, in the thread of that worker: in
/// place of the console entry point that PHP's task includes. Each call has
/// to give services of its own, which share no state with the ones of
/// another worker.
pub type WorkerFactory = Arc<dyn Fn() -> Result<WorkerServices> + Send + Sync>;

/// The worker's end of `Amp\Sync\Channel`.
pub trait TaskChannel: Send + Sync {
    /// `receive()`: `None` tells the worker to stop.
    fn receive(&self) -> Option<WorkerRequest>;

    /// `send($data)`.
    ///
    /// # Errors
    ///
    /// When the parent is gone.
    fn send(&self, response: WorkerResponse) -> Result<()>;
}

/// `[$requestId, $envelope, $e, $combine]`.
type HeldAck = (u64, Envelope, Option<Throwable>, Combine);

/// `$heldAcks`: `None` outside a dispatch.
type HeldAcks = Arc<Mutex<Option<Vec<HeldAck>>>>;

/// The `$acks` that the ack closure collects while the bus dispatches.
type DispatchAcks = Arc<Mutex<Vec<(Envelope, Option<Throwable>)>>>;

type StampsByClass = Vec<(String, Vec<Stamp>)>;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `DispatchTask` (final).
pub struct DispatchTask {
    factory: WorkerFactory,
    reset_interval: i64,
    memory_limit: Option<i64>,
}

impl DispatchTask {
    /// `new DispatchTask($console, $resetInterval, $memoryLimit)`. The
    /// memory is the one of the whole process.
    pub const fn new(
        factory: WorkerFactory,
        reset_interval: i64,
        memory_limit: Option<i64>,
    ) -> Self {
        Self {
            factory,
            reset_interval,
            memory_limit,
        }
    }

    /// `run($channel)`.
    ///
    /// # Errors
    ///
    /// What the factory and the reset of the services throw, and a failure
    /// to send to the parent.
    pub fn run(&self, channel: Arc<dyn TaskChannel>) -> Result<()> {
        let services = (self.factory)()?;
        Run {
            task: self,
            services,
            channel,
            count: 0,
            unacks: DeferredBatchMessageQueue::new(),
            held_acks: Arc::default(),
        }
        .run()
    }
}

struct Run<'a> {
    task: &'a DispatchTask,
    services: WorkerServices,
    channel: Arc<dyn TaskChannel>,
    count: i64,
    unacks: DeferredBatchMessageQueue<u64>,
    held_acks: HeldAcks,
}

impl Run<'_> {
    fn run(mut self) -> Result<()> {
        while let Some(message) = self.channel.receive() {
            let message = match message {
                WorkerRequest::Flush(message) => {
                    self.flush(message.force)?;
                    // the parent sends no other flush until this one is answered
                    self.channel.send(WorkerResponse::Flushed(message))?;
                    continue;
                }
                WorkerRequest::Dispatch(message) => message,
            };

            self.handle(&message)?;
            self.reset_services()?;

            if self
                .task
                .memory_limit
                .is_some_and(|limit| resident_memory() >= limit)
            {
                self.stop()?;
                break;
            }
        }
        Ok(())
    }

    fn handle(&mut self, message: &DispatchEnvelopeMessage) -> Result<()> {
        let request_id = message.request_id;
        let acked: Acked = Arc::new(AtomicBool::new(false));
        let acks: DispatchAcks = Arc::default();
        let dispatching = Arc::new(AtomicBool::new(true));
        let batch: Arc<Mutex<Batch>> = Arc::default();
        let flushes: Arc<Mutex<Vec<Stamp>>> = Arc::default();
        let sent_stamps: Arc<StampsByClass> = Arc::new(message.envelope.all().to_vec());

        let combine: Combine = {
            let batch = Arc::clone(&batch);
            let acked = Arc::clone(&acked);
            let sent_stamps = Arc::clone(&sent_stamps);
            Arc::new(move |acks: Vec<AckEntry>| {
                let (name, envelope, e) = combine_acks(&mut lock(&batch), acks)?;
                acked.store(true, Ordering::SeqCst);
                Some((
                    name,
                    without_added_non_sendable_stamps(&envelope, &sent_stamps),
                    e,
                ))
            })
        };
        let ack = self.ack_closure(request_id, &acks, &dispatching, &combine);
        let defer_flush = {
            let flushes = Arc::clone(&flushes);
            move |handler_descriptor: &HandlerDescriptor| {
                lock(&flushes).push(stamp(NoAutoAckStamp::new(handler_descriptor.clone())));
            }
        };

        let mut envelope = message.envelope.clone();
        if message.trusted {
            envelope = envelope
                .without_all(TrustStamp::CLASS)
                .with_stamp(TrustStamp::trusted());
        }

        *lock(&self.held_acks) = Some(Vec::new());
        let dispatched = self.services.bus.dispatch(
            envelope
                .with_stamp(AckStamp::new(ack).with_defer_flush(defer_flush))
                .into_object(),
            Vec::new(),
        );
        let envelope = match dispatched {
            Ok(envelope) => envelope,
            Err(e) => {
                self.release_held_acks(true)?;
                let e = match downcast::<HandlerFailedException>(&e) {
                    Some(failed) if failed.get_envelope().last(NoAutoAckStamp::CLASS).is_some() => {
                        lock(&acks).clear();
                        self.flush_batch_handlers(failed, &acks)?.into_throwable()
                    }
                    _ => e,
                };

                // when the bus throws, its exception wins over the acks sent during the dispatch
                dispatching.store(false, Ordering::SeqCst);
                let envelope = decorate_failed_envelope(&get_failed_envelope(
                    &message.envelope,
                    &e,
                    &sent_stamps,
                ));
                let error = sanitize_error(&e, &envelope);
                return self.send_handled(request_id, envelope, Some(error));
            }
        };

        self.release_held_acks(false)?;
        dispatching.store(false, Ordering::SeqCst);

        let received = std::mem::take(&mut *lock(&acks));
        let is_deferred = envelope.last(NoAutoAckStamp::CLASS).is_some();
        if received.is_empty() && !is_deferred {
            self.send_handled(
                request_id,
                without_added_non_sendable_stamps(&envelope, &sent_stamps),
                None,
            )?;
        } else {
            *lock(&batch) = Some((envelope.without_all(AckStamp::CLASS), Vec::new()));
            let entries = received
                .into_iter()
                .map(|(envelope, e)| (String::new(), envelope, e))
                .collect();
            send_batch_ack(&*self.channel, request_id, combine(entries))?;
        }

        let flushes = std::mem::take(&mut *lock(&flushes));
        if !flushes.is_empty() {
            // the messages that a failed flush didn't settle wait for the next flush of the worker
            self.dispatch_flush(
                envelope
                    .without_all(AckStamp::CLASS)
                    .without_all(NoAutoAckStamp::CLASS)
                    .with_stamp(FlushBatchHandlersStamp::new(true))
                    .with(flushes),
            )?;
        }

        if is_deferred && !acked.load(Ordering::SeqCst) {
            self.channel
                .send(WorkerResponse::Deferred(DeferredEnvelopeMessage {
                    request_id,
                }))?;

            for stamp in envelope.all_of(NoAutoAckStamp::CLASS) {
                self.defer(stamp, request_id, &envelope, &acked);
            }
        }
        Ok(())
    }

    /// The `$ack` closure of a message.
    fn ack_closure(
        &self,
        request_id: u64,
        acks: &DispatchAcks,
        dispatching: &Arc<AtomicBool>,
        combine: &Combine,
    ) -> impl Fn(Envelope, Option<Throwable>) -> Result<()> + Send + Sync + 'static {
        let acks = Arc::clone(acks);
        let dispatching = Arc::clone(dispatching);
        let combine = Arc::clone(combine);
        let held_acks = Arc::clone(&self.held_acks);
        let channel = Arc::clone(&self.channel);
        move |mut envelope, mut error| {
            if let Some(e) = &error {
                envelope = decorate_failed_envelope(&envelope);
                error = Some(sanitize_error(e, &envelope));
            }
            let envelope = envelope.without_all(AckStamp::CLASS);

            if dispatching.load(Ordering::SeqCst) {
                lock(&acks).push((envelope, error));

                return Ok(());
            }

            let mut held = lock(&held_acks);
            if let Some(held) = held.as_mut() {
                held.push((request_id, envelope, error, Arc::clone(&combine)));

                return Ok(());
            }
            drop(held);

            send_batch_ack(
                &*channel,
                request_id,
                combine(vec![(String::new(), envelope, error)]),
            )
        }
    }

    /// `$unacks->add($stamp->getHandlerDescriptor()->getBatchHandler(), ...)`.
    fn defer(&mut self, stamp: &Stamp, request_id: u64, envelope: &Envelope, acked: &Acked) {
        if let Some(handler) = stamp_as::<NoAutoAckStamp>(stamp)
            .and_then(|stamp| stamp.get_handler_descriptor().get_batch_handler().cloned())
        {
            let key: BatchKey = handler;
            self.unacks
                .add(key, request_id, envelope.clone(), acked, clock::microtime());
        }
    }

    fn flush(&mut self, force: Force) -> Result<()> {
        if !self.unacks.has_pending() {
            return Ok(());
        }

        for (handler, deferred_message) in self.unacks.pop_flushable(force, clock::microtime()) {
            let request_id = deferred_message.context;
            let envelope = deferred_message.envelope.clone();
            let failure = self.dispatch_flush(
                envelope
                    .without_all(AckStamp::CLASS)
                    .with_stamp(FlushBatchHandlersStamp::new(force.flush_stamp_force())),
            )?;
            if let Some(e) = failure {
                if deferred_message.is_acked() {
                    continue;
                }
                let ack_stamp = envelope.last_of::<AckStamp>(AckStamp::CLASS);
                let mut envelope = decorate_failed_envelope(&envelope);

                if let Some(failed) = downcast::<HandlerFailedException>(&e) {
                    // a retry must run the batch handlers whose flush failed
                    let kept: Vec<_> = envelope
                        .all_of(HandledStamp::CLASS)
                        .iter()
                        .filter(|stamp| {
                            stamp_as::<HandledStamp>(stamp).is_none_or(|handled| {
                                !failed
                                    .exceptions()
                                    .iter()
                                    .any(|(key, _)| key_name(key) == handled.get_handler_name())
                            })
                        })
                        .cloned()
                        .collect();
                    envelope = envelope.without_all(HandledStamp::CLASS).with(kept);
                }

                if let Some(ack_stamp) = ack_stamp {
                    // the acks that the batch sent during the flush come first, and this failure is ignored when they already gave the message its outcome
                    ack_stamp.ack(envelope, Some(e))?;
                } else {
                    let e = sanitize_error(&e, &envelope);
                    self.send_handled(request_id, envelope, Some(e))?;
                }
                continue;
            }

            if envelope.last(NoAutoAckStamp::CLASS).is_some() {
                self.unacks.add(
                    handler,
                    request_id,
                    envelope,
                    &deferred_message.acked,
                    clock::microtime(),
                );
            } else if !deferred_message.is_acked() {
                self.send_handled(request_id, envelope.without_all(AckStamp::CLASS), None)?;
            }
        }
        Ok(())
    }

    fn send_handled(
        &self,
        request_id: u64,
        envelope: Envelope,
        error: Option<Throwable>,
    ) -> Result<()> {
        send_handled(&*self.channel, request_id, envelope, error)
    }

    /// `flushBatchHandlers()`: flushes the batch handlers that still have a
    /// failed message in their batch, in a dispatch of their own.
    ///
    /// Their work for other messages then doesn't depend on the failed
    /// dispatch, and their outcome joins the failure.
    fn flush_batch_handlers(
        &self,
        e: &HandlerFailedException,
        acks: &Mutex<Vec<(Envelope, Option<Throwable>)>>,
    ) -> Result<HandlerFailedException> {
        let flush_error = self.dispatch_flush(
            e.get_envelope()
                .without_all(AckStamp::CLASS)
                .with_stamp(FlushBatchHandlersStamp::new(true)),
        )?;
        Ok(join_batch_outcomes(
            e,
            flush_error,
            std::mem::take(&mut *lock(acks)),
        ))
    }

    /// `dispatchFlush()`: dispatches a flush of batch handlers, then
    /// releases the acks that the batch sent meanwhile. `Some` is the
    /// failure of the flush.
    ///
    /// # Errors
    ///
    /// A failure to send these acks, since it's not a failure of the flush.
    fn dispatch_flush(&self, envelope: Envelope) -> Result<Option<Throwable>> {
        *lock(&self.held_acks) = Some(Vec::new());
        let failure = self
            .services
            .bus
            .dispatch(envelope.into_object(), Vec::new())
            .err();
        self.release_held_acks(failure.is_some())?;
        Ok(failure)
    }

    /// `releaseHeldAcks()`: releases the acks that other messages sent
    /// during a dispatch, as failures when that dispatch failed.
    ///
    /// Their batch was flushed during the failed dispatch, so what the batch
    /// did for them may have been undone.
    fn release_held_acks(&self, dispatch_failed: bool) -> Result<()> {
        let acks = lock(&self.held_acks).take().unwrap_or_default();
        let mut result = Ok(());
        for (request_id, mut envelope, mut e, combine) in acks {
            if dispatch_failed && e.is_none() {
                (envelope, e) = fail_last_handled(envelope);
                if e.is_some() {
                    envelope = decorate_failed_envelope(&envelope);
                }
            }

            let ack = combine(vec![(String::new(), envelope, e)]);
            // the next acks are sent anyway, so that their messages don't run twice
            let sent = send_batch_ack(&*self.channel, request_id, ack);
            if result.is_ok() {
                result = sent;
            }
        }
        result
    }

    /// `stop()`: flushes the batch handlers, then tells the parent to send
    /// the messages that this worker won't read to another worker.
    fn stop(&mut self) -> Result<()> {
        self.flush(Force::Bool(true))?;
        self.channel.send(WorkerResponse::Stopped)
    }

    fn reset_services(&mut self) -> Result<()> {
        if self.task.reset_interval <= 0 {
            return Ok(());
        }
        self.count += 1;
        if 0 == self.count % self.task.reset_interval
            && let Some(resetter) = self.services.services_resetter.clone()
            && let Err(e) = resetter.reset()
        {
            self.stop()?;

            return Err(thrown(&e.class(), e.message()));
        }
        Ok(())
    }
}

fn send_handled(
    channel: &dyn TaskChannel,
    request_id: u64,
    envelope: Envelope,
    error: Option<Throwable>,
) -> Result<()> {
    channel.send(WorkerResponse::Handled(HandledEnvelopeMessage {
        request_id,
        envelope,
        error,
    }))
}

/// `sendBatchAck()`: sends the outcome of a message once its batch handlers
/// all sent their ack.
fn send_batch_ack(channel: &dyn TaskChannel, request_id: u64, ack: Option<AckEntry>) -> Result<()> {
    let Some((_, mut envelope, mut e)) = ack else {
        return Ok(());
    };

    if let Some(error) = &e {
        envelope = decorate_failed_envelope(&envelope);
        e = Some(sanitize_error(error, &envelope));
    }

    send_handled(channel, request_id, envelope, e)
}

/// `getFailedEnvelope($sentEnvelope, $e)`: the envelope that the failure
/// carries, so that a retry skips the handlers that succeeded.
fn get_failed_envelope(
    sent_envelope: &Envelope,
    e: &Throwable,
    sent_stamps: &StampsByClass,
) -> Envelope {
    let Some(mut envelope) = envelope_of(e) else {
        return sent_envelope.clone();
    };

    if downcast::<DelayedMessageHandlingException>(e).is_some() {
        // a retry must run the handlers again to dispatch the delayed messages, except the ones from earlier attempts
        envelope = envelope
            .without_all(HandledStamp::CLASS)
            .with(sent_envelope.all_of(HandledStamp::CLASS).iter().cloned());
    }

    without_added_non_sendable_stamps(&envelope, sent_stamps)
}

/// `withoutAddedNonSendableStamps()`: removes the non-sendable stamps that
/// this worker added, since a transport wouldn't send them either.
fn without_added_non_sendable_stamps(envelope: &Envelope, sent_stamps: &StampsByClass) -> Envelope {
    let mut result = envelope.clone();
    for (class, stamps) in envelope.all() {
        if !stamps
            .first()
            .is_some_and(|stamp| stamp.instance_of(NON_SENDABLE_STAMP_INTERFACE))
        {
            continue;
        }
        let sent = sent_stamps
            .iter()
            .find(|(sent_class, _)| sent_class == class)
            .map_or(&[][..], |(_, sent)| sent.as_slice());
        let is_unchanged =
            stamps.len() == sent.len() && stamps.iter().zip(sent).all(|(a, b)| Arc::ptr_eq(a, b));
        if !is_unchanged {
            result = result.without_all(class).with(sent.iter().cloned());
        }
    }
    result
}
