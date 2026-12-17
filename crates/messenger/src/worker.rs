//! Port of Symfony\Component\Messenger\Worker.php and WorkerMetadata.php:
//! receives messages from the transports and dispatches them to the bus.
//!
//! PHP passes the worker to listeners by handle; [`Worker`] is that
//! handle (clones share the worker). The `\stdClass` receipts that track
//! keepalives are numbered [`Receipt`]s.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Worker.php WorkerMetadata.php

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use php_value::{PhpArray, Value};
use psr_log::{ContextValue, LoggerInterface, context};
use symfony_clock::{Clock, ClockInterface};
use symfony_event_dispatcher_contracts::{EventDispatcherInterface, EventObject};
use symfony_rate_limiter::RateLimiterFactoryInterface;

use crate::Envelope;
use crate::event::{
    WorkerMessageFailedEvent, WorkerMessageHandledEvent, WorkerMessageReceivedEvent,
    WorkerRateLimitedEvent, WorkerRunningEvent, WorkerStartedEvent, WorkerStoppedEvent,
};
use crate::exception::{
    DelayedMessageHandlingException, ExceptionClass, HandlerFailedException, MessengerException,
    Result, Throwable, ThrowableError, WrappedExceptions, downcast, envelope_of,
    from_dispatcher_error, thrown,
};
use crate::execution::{
    Acked, BatchKey, Combine, DeferredBatchMessageQueue, Force, MessageExecutionCallback,
    MessageExecutionStrategyInterface, OnAcknowledgeFn, OnHandled, OnHandledFn,
    SyncMessageExecutionStrategy, key_name,
};
use crate::message_bus::MessageBusInterface;
use crate::stamp::{
    AckStamp, ConsumedByWorkerStamp, FlushBatchHandlersStamp, HandledStamp, NoAutoAckStamp,
    ReceivedStamp, TransportMessageIdStamp, stamp_as,
};
use crate::transport::receiver::Receiver;

const QUEUE_RECEIVER_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Transport\\Receiver\\QueueReceiverInterface";
const KEEPALIVE_RECEIVER_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Transport\\Receiver\\KeepaliveReceiverInterface";
const REJECT_REDELIVERED: &str =
    "Symfony\\Component\\Messenger\\Exception\\RejectRedeliveredMessageException";

/// `WorkerMetadata`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkerMetadata {
    queue_names: Option<Vec<String>>,
    transport_names: Option<Vec<String>>,
}

impl WorkerMetadata {
    /// `new WorkerMetadata(['queueNames' => ..., 'transportNames' => ...])`.
    pub const fn new(
        queue_names: Option<Vec<String>>,
        transport_names: Option<Vec<String>>,
    ) -> Self {
        Self {
            queue_names,
            transport_names,
        }
    }

    /// `set(['queueNames' => $queueNames])`.
    pub fn set_queue_names(&mut self, queue_names: Option<Vec<String>>) {
        self.queue_names = queue_names;
    }

    /// `set(['transportNames' => $transportNames])`.
    pub fn set_transport_names(&mut self, transport_names: Vec<String>) {
        self.transport_names = Some(transport_names);
    }

    /// `getQueueNames()`.
    pub fn get_queue_names(&self) -> Option<&[String]> {
        self.queue_names.as_deref()
    }

    /// `getTransportNames()`.
    pub fn get_transport_names(&self) -> &[String] {
        self.transport_names.as_deref().unwrap_or_default()
    }
}

/// The options of [`Worker::run`].
#[derive(Debug, Clone, PartialEq)]
pub struct RunOptions {
    /// `sleep`: microseconds to sleep when no message was found.
    pub sleep: i64,
    /// `time_limit`: seconds the worker may handle messages.
    pub time_limit: Option<f64>,
    /// `queues`: the queues to consume from.
    pub queues: Option<Vec<String>>,
    /// `fetch_size`.
    pub fetch_size: Option<i64>,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            sleep: 1_000_000,
            time_limit: None,
            queues: None,
            fetch_size: None,
        }
    }
}

/// The optional arguments of `new Worker(...)`.
#[derive(Default)]
pub struct WorkerOptions {
    pub event_dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    pub logger: Option<Arc<dyn LoggerInterface>>,
    /// The rate limiter factories by transport name.
    pub rate_limiters: Option<Vec<(String, Arc<dyn RateLimiterFactoryInterface>)>>,
    /// `new Clock()` when `None`.
    pub clock: Option<Arc<dyn ClockInterface>>,
    pub message_execution_strategy: Option<Arc<dyn MessageExecutionStrategyInterface>>,
}

/// The `\stdClass` that tracks one delivery of a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Receipt(u64);

static NEXT_RECEIPT: AtomicU64 = AtomicU64::new(1);

impl Receipt {
    fn new() -> Self {
        Self(NEXT_RECEIPT.fetch_add(1, Ordering::Relaxed))
    }
}

/// `[$transportName, $envelope, $e, $combine, $receipt]`.
type PendingAck = (
    String,
    Envelope,
    Option<Throwable>,
    Option<Combine>,
    Option<Receipt>,
);

#[derive(Default)]
struct State {
    acks: Vec<PendingAck>,
    unacks: Option<DeferredBatchMessageQueue>,
    keepalives: Vec<(Receipt, String, Envelope)>,
    batch_receipts: Vec<(Weak<dyn std::any::Any + Send + Sync>, Receipt)>,
}

struct Inner {
    receivers: Vec<(String, Receiver)>,
    bus: Arc<dyn MessageBusInterface>,
    event_dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    logger: Option<Arc<dyn LoggerInterface>>,
    rate_limiters: Option<Vec<(String, Arc<dyn RateLimiterFactoryInterface>)>>,
    clock: Arc<dyn ClockInterface>,
    should_stop: AtomicBool,
    metadata: Mutex<WorkerMetadata>,
    state: Mutex<State>,
    completion_callback: MessageExecutionCallback,
    message_execution_strategy: Arc<dyn MessageExecutionStrategyInterface>,
}

/// `Worker`.
#[derive(Clone)]
pub struct Worker(Arc<Inner>);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `$this->preAck(...)` for a worker that may be gone.
fn pre_ack_fn(worker: Weak<Inner>, receipt: Option<Receipt>) -> OnHandledFn {
    Arc::new(
        move |envelope, transport_name, acked, e| match worker.upgrade() {
            Some(inner) => Worker(inner).pre_ack(envelope, transport_name, acked, e, receipt),
            None => Ok(()),
        },
    )
}

/// `$this->enqueueAck(...)` for a worker that may be gone.
fn enqueue_ack_fn(worker: Weak<Inner>, receipt: Option<Receipt>) -> OnAcknowledgeFn {
    Arc::new(move |transport_name, envelope, e, combine| {
        if let Some(inner) = worker.upgrade() {
            lock(&inner.state)
                .acks
                .push((transport_name, envelope, e, combine, receipt));
        }
    })
}

impl Worker {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Worker";

    /// `new Worker($receivers, $bus, ...)`: the receivers by transport
    /// name.
    pub fn new(
        receivers: Vec<(String, Receiver)>,
        bus: Arc<dyn MessageBusInterface>,
        options: WorkerOptions,
    ) -> Self {
        let transport_names = receivers.iter().map(|(name, _)| name.clone()).collect();
        Self(Arc::new_cyclic(|worker: &Weak<Inner>| {
            let completion_callback = MessageExecutionCallback::new(
                pre_ack_fn(worker.clone(), None),
                enqueue_ack_fn(worker.clone(), None),
            );
            let message_execution_strategy =
                options.message_execution_strategy.unwrap_or_else(|| {
                    Arc::new(SyncMessageExecutionStrategy::new(
                        Arc::clone(&bus),
                        enqueue_ack_fn(worker.clone(), None),
                    ))
                });
            Inner {
                receivers,
                bus,
                event_dispatcher: options.event_dispatcher,
                logger: options.logger,
                rate_limiters: options.rate_limiters,
                clock: options
                    .clock
                    .unwrap_or_else(|| Arc::new(Clock::new(None, None))),
                should_stop: AtomicBool::new(false),
                metadata: Mutex::new(WorkerMetadata::new(None, Some(transport_names))),
                state: Mutex::default(),
                completion_callback,
                message_execution_strategy,
            }
        }))
    }

    /// `$worker === $other`.
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    fn dispatch(&self, event: &mut dyn EventObject) -> Result<()> {
        match &self.0.event_dispatcher {
            Some(dispatcher) => dispatcher
                .dispatch(event, None)
                .map_err(from_dispatcher_error),
            None => Ok(()),
        }
    }

    /// `(float) $this->clock->now()->format('U.u')`.
    fn now(&self) -> f64 {
        self.0.clock.now().format("U.u").parse().unwrap_or_default()
    }

    fn receiver(&self, transport_name: &str) -> Result<&Receiver> {
        self.0
            .receivers
            .iter()
            .find(|(name, _)| name == transport_name)
            .map(|(_, receiver)| receiver)
            .ok_or_else(|| thrown("Error", "Call to a member function on null"))
    }

    fn info(&self, message: &str, context: psr_log::Context) {
        if let Some(logger) = &self.0.logger {
            logger.info(message, context);
        }
    }

    fn warning(&self, message: &str, context: psr_log::Context) {
        if let Some(logger) = &self.0.logger {
            logger.warning(message, context);
        }
    }

    /// `run($options)`: receives the messages and dispatches them to the
    /// bus until the worker is stopped.
    ///
    /// # Errors
    ///
    /// What a receiver, the bus (outside handling), a listener or a
    /// transport throws; a `RuntimeException` when `queues` is given and a
    /// receiver is not a `QueueReceiverInterface`.
    pub fn run(&self, options: &RunOptions) -> Result<()> {
        let queue_names = options.queues.clone().filter(|names| !names.is_empty());
        let end_time = options.time_limit.map(|limit| self.now() + limit);

        lock(&self.0.metadata).set_queue_names(options.queues.clone());

        self.dispatch(&mut WorkerStartedEvent::new(
            self.clone(),
            end_time,
            options.sleep,
        ))?;

        if queue_names.is_some() {
            // if queue names are specified, all receivers must implement the QueueReceiverInterface
            for (transport_name, receiver) in &self.0.receivers {
                if receiver.as_queue_receiver().is_none() {
                    return Err(MessengerException::new(
                        ExceptionClass::Runtime,
                        format!(
                            "Receiver for \"{transport_name}\" does not implement \"{QUEUE_RECEIVER_INTERFACE}\"."
                        ),
                    )
                    .into());
                }
            }
        }

        let result = self.run_loop(options, queue_names.as_deref(), end_time);
        self.close_receivers();
        result
    }

    fn run_loop(
        &self,
        options: &RunOptions,
        queue_names: Option<&[String]>,
        end_time: Option<f64>,
    ) -> Result<()> {
        while !self.0.should_stop.load(Ordering::SeqCst) {
            if let Some(end_time) = end_time
                && self.now() >= end_time
            {
                self.info(
                    "Worker stopped due to time limit of {timeLimit}s exceeded",
                    context([("timeLimit", time_limit_value(options.time_limit))]),
                );
                break;
            }

            let mut envelope_handled = false;
            let envelope_handled_start = self.now();
            let fetch_size = options.fetch_size.unwrap_or(1).max(1);
            let mut stopped = false;

            for (transport_name, receiver) in &self.0.receivers {
                let envelopes = match (queue_names, receiver.as_queue_receiver()) {
                    (Some(queue_names), Some(receiver)) => {
                        receiver.get_from_queues(queue_names, Some(fetch_size))?
                    }
                    _ => receiver.get(Some(fetch_size))?,
                };

                let mut receipts = VecDeque::new();

                if receiver.as_keepalive_receiver().is_some() {
                    // the transport delivered the whole batch: keep alive the messages that wait for their turn too
                    let mut state = lock(&self.0.state);
                    for envelope in &envelopes {
                        let receipt = Receipt::new();
                        receipts.push_back(receipt);
                        state
                            .keepalives
                            .push((receipt, transport_name.clone(), envelope.clone()));
                    }
                }

                let handled = self.handle_envelopes(
                    transport_name,
                    envelopes,
                    &mut receipts,
                    &mut envelope_handled,
                );
                // the rest of the batch is not handled when the worker stops or fails
                for unhandled in receipts {
                    self.remove_keepalive(unhandled);
                }
                if handled? {
                    stopped = true;
                    break;
                }

                // after handling a single receiver, quit and start the loop again
                // this should prevent multiple lower priority receivers from
                // blocking too long before the higher priority are checked
                if envelope_handled {
                    break;
                }
            }
            if stopped {
                break;
            }

            if !envelope_handled && self.flush(Force::Bool(false))? {
                continue;
            }

            if !self.flush(Force::After(30.0))? && !envelope_handled {
                let mut event = WorkerRunningEvent::new(self.clone(), true);
                self.dispatch(&mut event)?;

                if self.0.should_stop.load(Ordering::SeqCst) || event.should_skip_sleep() {
                    continue;
                }

                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_precision_loss,
                    reason = "PHP's (int) cast of a float of microseconds"
                )]
                let mut sleep =
                    (options.sleep as f64 - 1e6 * (self.now() - envelope_handled_start)) as i64;
                if 0 < sleep {
                    if let Some(end_time) = end_time {
                        #[expect(
                            clippy::cast_possible_truncation,
                            reason = "PHP's (int) ceil() of a float of microseconds"
                        )]
                        let remaining = (1e6 * (end_time - self.now())).ceil() as i64;
                        sleep = sleep.min(remaining);
                    }

                    if 0 < sleep {
                        #[expect(clippy::cast_precision_loss, reason = "PHP's $sleep / 1e6")]
                        let seconds = sleep as f64 / 1e6;
                        self.0
                            .clock
                            .sleep(seconds.into())
                            .map_err(|e| thrown("DateMalformedStringException", e.to_string()))?;
                    }
                }
            }
        }

        self.flush(Force::Bool(true))?;
        self.dispatch(&mut WorkerStoppedEvent::new(self.clone()))
    }

    /// The `foreach ($envelopes ...)` of one receiver: `true` when the
    /// worker was stopped.
    fn handle_envelopes(
        &self,
        transport_name: &str,
        envelopes: Vec<Envelope>,
        receipts: &mut VecDeque<Receipt>,
        envelope_handled: &mut bool,
    ) -> Result<bool> {
        for envelope in envelopes {
            *envelope_handled = true;
            let receipt = receipts.pop_front().unwrap_or_else(Receipt::new);

            self.rate_limit(transport_name)?;
            self.handle_message(envelope, transport_name, receipt)?;
            self.dispatch(&mut WorkerRunningEvent::new(self.clone(), false))?;

            if self.0.should_stop.load(Ordering::SeqCst) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn handle_message(
        &self,
        envelope: Envelope,
        transport_name: &str,
        receipt: Receipt,
    ) -> Result<()> {
        let mut event = WorkerMessageReceivedEvent::new(envelope, transport_name);
        self.dispatch(&mut event)?;
        let should_handle = event.should_handle(None);
        let envelope = event.into_envelope();

        if !should_handle {
            self.remove_keepalive(receipt);
            return Ok(());
        }

        let weak = Arc::downgrade(&self.0);
        let on_handled = MessageExecutionCallback::new(
            pre_ack_fn(weak.clone(), Some(receipt)),
            enqueue_ack_fn(weak, Some(receipt)),
        );

        self.0.message_execution_strategy.execute(
            envelope.with([
                Arc::new(ReceivedStamp::new(transport_name)) as crate::stamp::Stamp,
                Arc::new(ConsumedByWorkerStamp::new()),
            ]),
            transport_name,
            &OnHandled::Callback(on_handled),
        )
    }

    fn pre_ack(
        &self,
        envelope: Envelope,
        transport_name: &str,
        acked: &Acked,
        e: Option<Throwable>,
        receipt: Option<Receipt>,
    ) -> Result<()> {
        let receipt = receipt.unwrap_or_else(|| self.find_receipt(&envelope, transport_name));
        let has_no_auto_ack = envelope.last(NoAutoAckStamp::CLASS).is_some();

        if !acked.load(Ordering::SeqCst) && !has_no_auto_ack {
            lock(&self.0.state).acks.push((
                transport_name.to_owned(),
                envelope,
                e,
                None,
                Some(receipt),
            ));
        } else if has_no_auto_ack {
            let now = self.now();
            let mut state = lock(&self.0.state);
            for stamp in envelope.all_of(NoAutoAckStamp::CLASS) {
                let Some(handler) = stamp_as::<NoAutoAckStamp>(stamp)
                    .and_then(|stamp| stamp.get_handler_descriptor().get_batch_handler().cloned())
                else {
                    continue;
                };
                let key: BatchKey = handler;
                set_batch_receipt(&mut state.batch_receipts, &key, receipt);
                state
                    .unacks
                    .get_or_insert_with(DeferredBatchMessageQueue::new)
                    .add(key, transport_name, envelope.clone(), acked, now);
            }
        }

        self.ack().map(|_| ())
    }

    fn ack(&self) -> Result<bool> {
        let acks = std::mem::take(&mut lock(&self.0.state).acks);
        let had_acks = !acks.is_empty();

        for (transport_name, envelope, e, combine, receipt) in acks {
            let receipt = receipt.unwrap_or_else(|| self.find_receipt(&envelope, &transport_name));
            let (transport_name, envelope, e) = match combine {
                Some(combine) => match combine(vec![(transport_name, envelope, e)]) {
                    Some(ack) => ack,
                    None => continue,
                },
                None => (transport_name, envelope, e),
            };
            let receiver = self.receiver(&transport_name)?;

            if let Some(e) = e {
                let reject_first = e.is_a(REJECT_REDELIVERED);
                if reject_first {
                    // redelivered messages are rejected first so that continuous failures in an event listener or while
                    // publishing for retry does not cause infinite redelivery loops
                    self.remove_keepalive(receipt);
                    receiver.reject(&envelope)?;
                }

                let mut envelope = envelope_of(&e).unwrap_or(envelope);

                if downcast::<DelayedMessageHandlingException>(&e).is_some() {
                    // a retry must run the handlers again, so that they dispatch the delayed messages that failed again
                    envelope = envelope.without_all(HandledStamp::CLASS);
                }

                let mut failed_event = WorkerMessageFailedEvent::new(envelope, &transport_name, e);
                self.dispatch(&mut failed_event)?;
                let will_retry = failed_event.will_retry();
                let envelope = failed_event.into_envelope();

                if !reject_first {
                    self.remove_keepalive(receipt);

                    if will_retry {
                        receiver.ack(&envelope)?;
                    } else {
                        receiver.reject(&envelope)?;
                    }
                }

                continue;
            }

            let mut handled_event = WorkerMessageHandledEvent::new(envelope, &transport_name);
            self.dispatch(&mut handled_event)?;
            let envelope = handled_event.into_envelope();

            if self.0.logger.is_some() {
                self.info(
                    "{class} was handled successfully (acknowledging to transport).",
                    context([
                        ("class", Value::from(envelope.message_class())),
                        ("message_id", message_id(&envelope)),
                    ]),
                );
            }

            self.remove_keepalive(receipt);
            receiver.ack(&envelope)?;
        }

        Ok(had_acks)
    }

    fn rate_limit(&self, transport_name: &str) -> Result<()> {
        let Some(rate_limiters) = &self.0.rate_limiters else {
            return Ok(());
        };
        let Some((_, factory)) = rate_limiters
            .iter()
            .find(|(name, _)| name == transport_name)
        else {
            return Ok(());
        };

        let limiter_error = |e: symfony_rate_limiter::Error| thrown(e.class(), e.to_string());
        let rate_limiter = factory.create(None).map_err(limiter_error)?;
        if rate_limiter
            .consume(1)
            .map_err(limiter_error)?
            .is_accepted()
        {
            return Ok(());
        }

        self.info(
            "Transport {transport} is being rate limited, waiting for token to become available...",
            context([("transport", transport_name)]),
        );

        self.dispatch(&mut WorkerRateLimitedEvent::new(
            Arc::clone(&rate_limiter),
            transport_name,
        ))?;
        rate_limiter.reserve(1, None).map_err(limiter_error)?.wait();
        rate_limiter.consume(1).map_err(limiter_error)?;
        Ok(())
    }

    fn flush(&self, force: Force) -> Result<bool> {
        let flushed = self.0.message_execution_strategy.flush(
            &OnHandled::Callback(self.0.completion_callback.clone()),
            force,
        )?;

        let now = self.now();
        let unacks = {
            let mut state = lock(&self.0.state);
            match &mut state.unacks {
                Some(unacks) if unacks.has_pending() => unacks.pop_flushable(force, now),
                _ => return Ok(flushed),
            }
        };

        if unacks.is_empty() {
            return Ok(flushed);
        }

        for (handler, deferred_message) in unacks {
            let receipt = take_batch_receipt(&mut lock(&self.0.state).batch_receipts, &handler)
                .unwrap_or_else(Receipt::new);

            if deferred_message.is_acked() {
                continue;
            }
            let transport_name = deferred_message.transport_name.clone();
            let envelope = deferred_message.envelope.clone();
            let held_acks = lock(&self.0.state).acks.len();
            let dispatched = self.0.bus.dispatch(
                envelope
                    .without_all(AckStamp::CLASS)
                    .with_stamp(FlushBatchHandlersStamp::new(force.flush_stamp_force()))
                    .into_object(),
                Vec::new(),
            );
            if let Err(e) = dispatched {
                self.fail_held_acks(held_acks);

                if !deferred_message.is_acked() {
                    let mut envelope = envelope.without_all(NoAutoAckStamp::CLASS);
                    let mut e = e;

                    if let Some(handler_failed) = downcast::<HandlerFailedException>(&e) {
                        // a retry must run the batch handlers whose flush failed
                        let failed = handler_failed.exceptions().to_vec();
                        let kept: Vec<_> = envelope
                            .all_of(HandledStamp::CLASS)
                            .iter()
                            .filter(|stamp| {
                                stamp_as::<HandledStamp>(stamp).is_none_or(|handled| {
                                    !failed
                                        .iter()
                                        .any(|(key, _)| key_name(key) == handled.get_handler_name())
                                })
                            })
                            .cloned()
                            .collect();
                        envelope = envelope.without_all(HandledStamp::CLASS).with(kept);
                        e = HandlerFailedException::new(envelope.clone(), failed).into_throwable();
                    }

                    if let Some(ack_stamp) = envelope.last_of::<AckStamp>(AckStamp::CLASS) {
                        // the acks that the batch sent during the flush come first, and this failure is ignored when they already gave the message its outcome
                        ack_stamp.ack(envelope, Some(e))?;
                    } else {
                        lock(&self.0.state).acks.push((
                            transport_name,
                            envelope,
                            Some(e),
                            None,
                            Some(receipt),
                        ));
                    }
                }
                continue;
            }

            if deferred_message.is_acked() {
                continue;
            }

            let no_auto_ack_handler = envelope.last(NoAutoAckStamp::CLASS).and_then(|stamp| {
                stamp_as::<NoAutoAckStamp>(&stamp)
                    .and_then(|s| s.get_handler_descriptor().get_batch_handler().cloned())
            });
            let has_no_auto_ack = envelope.last(NoAutoAckStamp::CLASS).is_some();
            let mut state = lock(&self.0.state);
            if !has_no_auto_ack {
                state
                    .acks
                    .push((transport_name, envelope, None, None, Some(receipt)));
            } else if let Some(handler) = no_auto_ack_handler {
                let key: BatchKey = handler;
                set_batch_receipt(&mut state.batch_receipts, &key, receipt);
                state
                    .unacks
                    .get_or_insert_with(DeferredBatchMessageQueue::new)
                    .add(key, transport_name, envelope, &deferred_message.acked, now);
            }
        }

        Ok(self.ack()? || flushed)
    }

    /// `stop()`.
    pub fn stop(&self) {
        let transport_names = lock(&self.0.metadata).get_transport_names().to_vec();
        self.info(
            "Stopping worker.",
            context([(
                "transport_names",
                Value::Array(string_list(transport_names)),
            )]),
        );

        self.0.should_stop.store(true, Ordering::SeqCst);
    }

    /// `keepalive($seconds)`: asks the transports to keep the messages
    /// in flight alive.
    ///
    /// # Errors
    ///
    /// A `RuntimeException` when a receiver is not a
    /// `KeepaliveReceiverInterface`. A failing keepalive is only logged.
    pub fn keepalive(&self, seconds: Option<i64>) -> Result<()> {
        let keepalives = lock(&self.0.state).keepalives.clone();
        for (_, transport_name, envelope) in keepalives {
            let receiver = self.receiver(&transport_name)?;

            let Some(receiver) = receiver.as_keepalive_receiver() else {
                return Err(MessengerException::new(
                    ExceptionClass::Runtime,
                    format!(
                        "Receiver for \"{transport_name}\" does not implement \"{KEEPALIVE_RECEIVER_INTERFACE}\"."
                    ),
                )
                .into());
            };

            let context = context([
                ("transport", ContextValue::from(transport_name.as_str())),
                ("message_id", ContextValue::from(message_id(&envelope))),
            ]);
            self.info("Sending keepalive request.", context.clone());

            if let Err(e) = receiver.keepalive(&envelope, seconds) {
                // the alarm is raised at any point of the program, so an error thrown from here
                // surfaces wherever the worker happened to be: it stops the worker, or it is read
                // as a failure of the message that was being handled at that moment
                let mut context = context;
                context.push((
                    "error".to_owned(),
                    ContextValue::Value(Value::String(e.message())),
                ));
                context.push((
                    "exception".to_owned(),
                    ContextValue::Exception(Arc::new(ThrowableError(e))),
                ));
                self.warning("Keepalive request failed: {error}", context);
            }
        }
        Ok(())
    }

    /// `getMetadata()`.
    pub fn get_metadata(&self) -> WorkerMetadata {
        lock(&self.0.metadata).clone()
    }

    /// `failHeldAcks($offset)`: the acks that messages sent during a
    /// failed dispatch become failures: their batch was flushed during that
    /// dispatch, so what the batch did for them may have been undone.
    fn fail_held_acks(&self, offset: usize) {
        let mut state = lock(&self.0.state);
        for ack in state.acks.iter_mut().skip(offset) {
            if ack.2.is_some() || ack.1.last(HandledStamp::CLASS).is_none() {
                continue;
            }
            let (envelope, e) = crate::execution::fail_last_handled(ack.1.clone());
            ack.1 = envelope;
            ack.2 = e;
        }
    }

    fn find_receipt(&self, envelope: &Envelope, transport_name: &str) -> Receipt {
        lock(&self.0.state)
            .keepalives
            .iter()
            .find(|(_, name, received)| {
                name == transport_name
                    && Arc::ptr_eq(received.get_message(), envelope.get_message())
            })
            .map_or_else(Receipt::new, |(receipt, _, _)| *receipt)
    }

    fn remove_keepalive(&self, receipt: Receipt) {
        lock(&self.0.state)
            .keepalives
            .retain(|(r, _, _)| *r != receipt);
    }

    fn close_receivers(&self) {
        for (transport_name, receiver) in &self.0.receivers {
            let Some(receiver) = receiver.as_closeable() else {
                continue;
            };

            if let Err(e) = receiver.close() {
                self.warning(
                    "Closing the transport \"{transport}\" failed: {error}",
                    context([
                        ("transport", ContextValue::from(transport_name.as_str())),
                        ("error", ContextValue::Value(Value::String(e.message()))),
                        (
                            "exception",
                            ContextValue::Exception(Arc::new(ThrowableError(e))),
                        ),
                    ]),
                );
            }
        }
    }
}

/// A PHP list of strings.
fn string_list(strings: Vec<String>) -> PhpArray {
    let mut list = PhpArray::new();
    for string in strings {
        list.push(Value::from(string)).ok();
    }
    list
}

/// `$envelope->last(TransportMessageIdStamp::class)?->getId()`.
pub(crate) fn message_id(envelope: &Envelope) -> Value {
    envelope
        .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS)
        .map_or(Value::Null, |stamp| stamp.get_id().clone())
}

/// The `time_limit` option as the context value: an int when whole.
fn time_limit_value(time_limit: Option<f64>) -> Value {
    match time_limit {
        None => Value::Null,
        #[expect(
            clippy::cast_possible_truncation,
            reason = "only a whole number of seconds is shown as an int"
        )]
        Some(limit) if limit.fract() == 0.0 && limit.abs() < 9.0e15 => Value::Int(limit as i64),
        Some(limit) => Value::Float(limit),
    }
}

/// `$this->batchReceipts[$handler] = $receipt`.
fn set_batch_receipt(
    receipts: &mut Vec<(Weak<dyn std::any::Any + Send + Sync>, Receipt)>,
    handler: &BatchKey,
    receipt: Receipt,
) {
    receipts.retain(|(weak, _)| weak.strong_count() > 0);
    let weak = Arc::downgrade(handler);
    match receipts.iter_mut().find(|(w, _)| Weak::ptr_eq(w, &weak)) {
        Some(entry) => entry.1 = receipt,
        None => receipts.push((weak, receipt)),
    }
}

/// `$receipt = $this->batchReceipts[$handler]; unset(...)`.
fn take_batch_receipt(
    receipts: &mut Vec<(Weak<dyn std::any::Any + Send + Sync>, Receipt)>,
    handler: &BatchKey,
) -> Option<Receipt> {
    let weak = Arc::downgrade(handler);
    let at = receipts.iter().position(|(w, _)| Weak::ptr_eq(w, &weak))?;
    Some(receipts.remove(at).1)
}
