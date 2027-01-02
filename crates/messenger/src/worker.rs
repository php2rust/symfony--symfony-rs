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
use std::time::Duration;

use php2rs_compatibility_tools::value::{PhpArray, Value, clock};
use psr_log::{ContextValue, LoggerInterface, context};
use symfony_clock::{Clock, ClockInterface};
use symfony_event_dispatcher_contracts::{EventDispatcherInterface, EventObject};
use symfony_rate_limiter::RateLimiterFactoryInterface;

use crate::Envelope;
use crate::cooldown::{CooldownStatus, CooldownStrategyInterface};
use crate::event::{
    WorkerMessageFailedEvent, WorkerMessageHandledEvent, WorkerMessageReceivedEvent,
    WorkerRateLimitedEvent, WorkerRunningEvent, WorkerStartedEvent, WorkerStoppedEvent,
    WorkerTransportCoolingDownEvent,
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
    AckStamp, BusNameStamp, ConsumedByWorkerStamp, FlushBatchHandlersStamp, HandledStamp,
    NoAutoAckStamp, ReceivedStamp, TransportMessageIdStamp, stamp_as,
};
use crate::transport::receiver::{LazyEnvelopes, Receiver};

/// How often a wait for the rate limiter looks for the stop of the worker.
const RATE_LIMIT_WAIT_STEP: Duration = Duration::from_millis(50);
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
    /// `stop_when_empty`: whether to stop once the receivers have no
    /// message left (a receiver that is cooling down or fails to fetch
    /// counts as having none), after the messages in flight and the pending
    /// batches are handled.
    pub stop_when_empty: bool,
    /// `bus_name`: the bus that handles the messages, in place of the one
    /// they name.
    pub bus_name: Option<String>,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            sleep: 1_000_000,
            time_limit: None,
            queues: None,
            fetch_size: None,
            stop_when_empty: false,
            bus_name: None,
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
    /// The cooldown strategies by transport name.
    pub cooldown_strategies: Vec<(String, Arc<dyn CooldownStrategyInterface>)>,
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

/// The messages that a receiver gives.
enum Envelopes<'a> {
    /// Those that were read.
    List(VecDeque<Envelope>),
    /// A generator, which reads each message when the worker asks for it.
    Lazy(LazyEnvelopes<'a>),
}

/// The messages of a run that wait for their turn, by transport name.
#[derive(Default)]
struct Waiting<'a> {
    /// `$bufferedEnvelopes`: what is left of a batch when the execution
    /// strategy paused the consumption.
    envelopes: Vec<(String, Envelopes<'a>)>,
    /// `$waitingReceipts`.
    receipts: Vec<(String, VecDeque<Receipt>)>,
    /// `$endTime`.
    end_time: Option<f64>,
}

impl Waiting<'_> {
    fn receipts_of(&mut self, transport_name: &str) -> &mut VecDeque<Receipt> {
        let at = self
            .receipts
            .iter()
            .position(|(name, _)| name == transport_name)
            .unwrap_or_else(|| {
                self.receipts
                    .push((transport_name.to_owned(), VecDeque::new()));
                self.receipts.len() - 1
            });
        &mut self.receipts[at].1
    }
}

/// How the turn over the receivers ended.
enum Turn {
    /// `continue 2`: the receivers are polled again at once.
    Again,
    Done {
        envelope_handled: bool,
    },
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
    /// The statuses of the transports the worker skips because they are
    /// cooling down.
    cooling_down_transports: Vec<(String, CooldownStatus)>,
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
    cooldown_strategies: Vec<(String, Arc<dyn CooldownStrategyInterface>)>,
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
                cooldown_strategies: options.cooldown_strategies,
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

    /// `$this->clock->now()` in seconds.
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

        self.info("Starting worker.", self.transport_names_context());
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
        let mut waiting = Waiting {
            end_time,
            ..Waiting::default()
        };
        let result = self.consume(options, queue_names, end_time, &mut waiting);

        // the rest of the batches is not handled when the worker stops or fails
        for (_, receipts) in waiting.receipts {
            for receipt in receipts {
                self.remove_keepalive(receipt);
            }
        }
        result?;

        self.flush(Force::Bool(true))?;
        self.dispatch(&mut WorkerStoppedEvent::new(self.clone()))
    }

    fn should_stop(&self) -> bool {
        self.0.should_stop.load(Ordering::SeqCst)
    }

    fn consume<'a>(
        &'a self,
        options: &RunOptions,
        queue_names: Option<&[String]>,
        end_time: Option<f64>,
        waiting: &mut Waiting<'a>,
    ) -> Result<()> {
        let strategy = &self.0.message_execution_strategy;
        let completion = OnHandled::Callback(self.0.completion_callback.clone());
        while !self.should_stop() {
            if let Some(end_time) = end_time
                && self.now() >= end_time
            {
                self.info(
                    "Worker stopped due to time limit of {timeLimit}s exceeded",
                    context([("timeLimit", time_limit_value(options.time_limit))]),
                );
                break;
            }

            let envelope_handled_start = self.now();

            if strategy.should_pause_consumption() && strategy.wait(&completion, None)? {
                if self.should_stop() {
                    break;
                }

                continue;
            }

            let envelope_handled = match self.consume_receivers(options, queue_names, waiting)? {
                Turn::Again => continue,
                Turn::Done { envelope_handled } => envelope_handled,
            };

            if !envelope_handled && self.flush(Force::Bool(false))? {
                continue;
            }

            if self.flush(Force::After(30.0))? || envelope_handled {
                continue;
            }

            if options.stop_when_empty {
                // the messages in flight and the pending batches can dispatch new messages
                if self.flush(Force::Bool(true))? {
                    continue;
                }

                self.log_empty();
                break;
            }

            let mut event = WorkerRunningEvent::new(self.clone(), true);
            self.dispatch(&mut event)?;

            if self.should_stop() || event.should_skip_sleep() {
                continue;
            }

            self.sleep(options.sleep, envelope_handled_start, end_time, &completion)?;
        }

        Ok(())
    }

    /// The `foreach` over the receivers.
    fn consume_receivers<'a>(
        &'a self,
        options: &RunOptions,
        queue_names: Option<&[String]>,
        waiting: &mut Waiting<'a>,
    ) -> Result<Turn> {
        let fetch_size = options.fetch_size.unwrap_or(1).max(1);
        // drain buffered envelopes first: they are already off the broker and must not
        // be starved by fetching new messages from higher-priority receivers
        let (buffered, others): (Vec<_>, Vec<_>) =
            self.0.receivers.iter().partition(|(name, _)| {
                waiting
                    .envelopes
                    .iter()
                    .any(|(transport, _)| transport == name)
            });

        for (transport_name, receiver) in buffered.into_iter().chain(others) {
            let is_connection_keepalive = receiver.is_connection_keepalive_receiver();
            let (envelope, envelopes) = if let Some(at) = waiting
                .envelopes
                .iter()
                .position(|(transport, _)| transport == transport_name)
            {
                let (_, mut envelopes) = waiting.envelopes.remove(at);
                // advance past the last handled envelope now that the worker is ready
                // again; lazy receivers fetch from the broker only at this point
                let Some(envelope) = self.next_envelope(transport_name, &mut envelopes)? else {
                    // the buffer is drained: poll the receivers again, in their order of priority
                    return Ok(Turn::Again);
                };
                (Some(envelope), envelopes)
            } else {
                if self.is_cooling_down(transport_name)? {
                    continue;
                }

                let mut envelopes =
                    self.fetch(transport_name, receiver, queue_names, fetch_size)?;

                if receiver.as_keepalive_receiver().is_some() && !is_connection_keepalive {
                    // the transport delivered the whole batch: keep alive the messages that wait for their turn too
                    let mut batch = VecDeque::new();
                    while let Some(envelope) = self.next_envelope(transport_name, &mut envelopes)? {
                        batch.push_back(envelope);
                    }
                    let receipts = batch
                        .iter()
                        .map(|envelope| self.keep_alive(transport_name, envelope))
                        .collect::<Vec<_>>();
                    waiting.receipts_of(transport_name).extend(receipts);
                    envelopes = Envelopes::List(batch);
                }
                let envelope = self.next_envelope(transport_name, &mut envelopes)?;
                (envelope, envelopes)
            };

            if self.handle_envelopes(
                transport_name,
                envelope,
                envelopes,
                is_connection_keepalive,
                options,
                waiting,
            )? {
                // after handling a single receiver, quit and start the loop again
                // this should prevent multiple lower priority receivers from
                // blocking too long before the higher priority are checked
                return Ok(Turn::Done {
                    envelope_handled: true,
                });
            }
        }

        Ok(Turn::Done {
            envelope_handled: false,
        })
    }

    /// The `for` over the envelopes of one receiver, from `envelope` on:
    /// whether there was one.
    fn handle_envelopes<'a>(
        &'a self,
        transport_name: &str,
        mut next: Option<Envelope>,
        mut envelopes: Envelopes<'a>,
        is_connection_keepalive: bool,
        options: &RunOptions,
        waiting: &mut Waiting<'a>,
    ) -> Result<bool> {
        let mut envelope_handled = false;
        while let Some(envelope) = next {
            envelope_handled = true;
            let receipt = if is_connection_keepalive {
                self.keep_alive(transport_name, &envelope)
            } else {
                waiting
                    .receipts_of(transport_name)
                    .pop_front()
                    .unwrap_or_else(Receipt::new)
            };

            self.rate_limit(transport_name)?;
            self.handle_message(
                envelope,
                transport_name,
                receipt,
                options.bus_name.as_deref(),
            )?;
            self.dispatch(&mut WorkerRunningEvent::new(self.clone(), false))?;

            if self.0.message_execution_strategy.should_pause_consumption() {
                waiting
                    .envelopes
                    .push((transport_name.to_owned(), envelopes));
                break;
            }

            if self.should_stop() || waiting.end_time.is_some_and(|end| self.now() >= end) {
                break;
            }

            next = self.next_envelope(transport_name, &mut envelopes)?;
        }
        Ok(envelope_handled)
    }

    /// Adds a message to the ones that `keepalive()` keeps alive.
    fn keep_alive(&self, transport_name: &str, envelope: &Envelope) -> Receipt {
        let receipt = Receipt::new();
        lock(&self.0.state)
            .keepalives
            .push((receipt, transport_name.to_owned(), envelope.clone()));
        receipt
    }

    fn cooldown_strategy(
        &self,
        transport_name: &str,
    ) -> Option<&Arc<dyn CooldownStrategyInterface>> {
        self.0
            .cooldown_strategies
            .iter()
            .find(|(name, _)| name == transport_name)
            .map(|(_, strategy)| strategy)
    }

    /// Whether to skip a transport because it is cooling down.
    fn is_cooling_down(&self, transport_name: &str) -> Result<bool> {
        let status = self
            .cooldown_strategy(transport_name)
            .map(|strategy| strategy.check_status(transport_name))
            .transpose()?
            .filter(CooldownStatus::is_cooling_down);
        let is_known = lock(&self.0.state)
            .cooling_down_transports
            .iter()
            .any(|(name, _)| name == transport_name);
        let Some(status) = status else {
            if is_known {
                lock(&self.0.state)
                    .cooling_down_transports
                    .retain(|(name, _)| name != transport_name);
            }
            return Ok(false);
        };

        if !is_known {
            self.dispatch(&mut WorkerTransportCoolingDownEvent::new(
                transport_name,
                status.clone(),
            ))?;
        }
        let mut state = lock(&self.0.state);
        match state
            .cooling_down_transports
            .iter_mut()
            .find(|(name, _)| name == transport_name)
        {
            Some((_, known)) => *known = status,
            None => state
                .cooling_down_transports
                .push((transport_name.to_owned(), status)),
        }
        drop(state);
        Ok(true)
    }

    fn fetch<'a>(
        &self,
        transport_name: &str,
        receiver: &'a Receiver,
        queue_names: Option<&[String]>,
        fetch_size: i64,
    ) -> Result<Envelopes<'a>> {
        if let Some(envelopes) = receiver.get_lazily(queue_names, fetch_size) {
            return Ok(Envelopes::Lazy(envelopes));
        }

        let envelopes = match (queue_names, receiver.as_queue_receiver()) {
            (Some(queue_names), Some(receiver)) => {
                receiver.get_from_queues(queue_names, Some(fetch_size))
            }
            _ => receiver.get(Some(fetch_size)),
        };
        let envelopes = match envelopes {
            Ok(envelopes) => envelopes,
            Err(e) => {
                self.fetch_failed(transport_name, e)?;
                Vec::new()
            }
        };

        Ok(Envelopes::List(envelopes.into()))
    }

    /// The next message of `envelopes`: `None` after the last one, or when
    /// a cooldown strategy took the failure of the transport.
    fn next_envelope(
        &self,
        transport_name: &str,
        envelopes: &mut Envelopes<'_>,
    ) -> Result<Option<Envelope>> {
        let failure = match envelopes {
            Envelopes::List(envelopes) => return Ok(envelopes.pop_front()),
            Envelopes::Lazy(lazy) => match lazy.next() {
                None => return Ok(None),
                Some(Ok(envelope)) => return Ok(Some(envelope)),
                Some(Err(e)) => e,
            },
        };
        // a generator that threw is finished
        *envelopes = Envelopes::List(VecDeque::new());
        self.fetch_failed(transport_name, failure)?;
        Ok(None)
    }

    /// The `catch` of `fetch()`: a `TransportException` is for the cooldown
    /// strategy of the transport, when it has one.
    fn fetch_failed(&self, transport_name: &str, e: Throwable) -> Result<()> {
        if !e.is_a(ExceptionClass::Transport.fqcn()) {
            return Err(e);
        }
        let Some(strategy) = self.cooldown_strategy(transport_name) else {
            return Err(e);
        };

        self.warning(
            "Fetching messages from transport {transport} failed: {error}",
            context([
                ("transport", ContextValue::from(transport_name)),
                ("error", ContextValue::Value(Value::String(e.message()))),
                (
                    "exception",
                    ContextValue::Exception(Arc::new(ThrowableError(Arc::clone(&e)))),
                ),
            ]),
        );
        strategy.record_failure(transport_name, None, &e)
    }

    fn log_empty(&self) {
        let transports: Vec<String> = lock(&self.0.state)
            .cooling_down_transports
            .iter()
            .map(|(name, _)| name.clone())
            .collect();
        if transports.is_empty() {
            self.info(
                "Worker stopped because no message was available",
                psr_log::Context::new(),
            );
        } else {
            self.info(
                "Worker stopped because no message was available outside of the transports that are cooling down: {transports}",
                context([("transports", transports.join(", "))]),
            );
        }
    }

    /// Sleeps the rest of the `sleep` microseconds, until the end time or
    /// the end of a cooldown at most.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "PHP's casts between floats and ints of microseconds"
    )]
    fn sleep(
        &self,
        sleep: i64,
        start: f64,
        end_time: Option<f64>,
        completion: &OnHandled,
    ) -> Result<()> {
        let mut sleep = (sleep as f64 - 1e6 * (self.now() - start)) as i64;
        if sleep <= 0 {
            return Ok(());
        }

        if let Some(end_time) = end_time {
            sleep = sleep.min((1e6 * (end_time - self.now())).ceil() as i64);
        }

        let ends: Vec<f64> = lock(&self.0.state)
            .cooling_down_transports
            .iter()
            .filter_map(|(_, status)| status.get_end()?.format("U.u").parse().ok())
            .collect();
        for end in ends {
            sleep = (sleep as f64).min((1e6 * (end - self.now())).ceil()) as i64;
        }

        if sleep <= 0 {
            return Ok(());
        }

        let sleep_start = self.now();
        // messages in flight are acknowledged as soon as they are handled, instead of after the sleep
        if self
            .0
            .message_execution_strategy
            .wait(completion, Some(sleep as f64 / 1e6))?
        {
            return Ok(());
        }
        sleep -= (1e6 * (self.now() - sleep_start)) as i64;
        if 0 < sleep {
            self.0
                .clock
                .sleep((sleep as f64 / 1e6).into())
                .map_err(|e| thrown("DateMalformedStringException", e.to_string()))?;
        }
        Ok(())
    }

    /// `['transport_names' => $this->metadata->getTransportNames()]`.
    fn transport_names_context(&self) -> psr_log::Context {
        let transport_names = lock(&self.0.metadata).get_transport_names().to_vec();
        context([(
            "transport_names",
            Value::Array(string_list(transport_names)),
        )])
    }

    fn handle_message(
        &self,
        envelope: Envelope,
        transport_name: &str,
        receipt: Receipt,
        bus_name: Option<&str>,
    ) -> Result<()> {
        let mut event = WorkerMessageReceivedEvent::new(envelope, transport_name);
        self.dispatch(&mut event)?;
        let should_handle = event.should_handle(None);
        let mut envelope = event.into_envelope();

        if !should_handle {
            self.remove_keepalive(receipt);
            return Ok(());
        }

        if let Some(bus_name) = bus_name
            && envelope
                .last_of::<BusNameStamp>(BusNameStamp::CLASS)
                .is_none_or(|stamp| stamp.get_bus_name() != bus_name)
        {
            envelope = envelope
                .without_all(BusNameStamp::CLASS)
                .with_stamp(BusNameStamp::new(bus_name));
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

                let envelope = match envelope_of(&e) {
                    // Re-dispatch failed delayed messages without repeating handlers from earlier attempts.
                    Some(failed) if downcast::<DelayedMessageHandlingException>(&e).is_some() => {
                        failed
                            .without_all(HandledStamp::CLASS)
                            .with(envelope.all_of(HandledStamp::CLASS).iter().cloned())
                    }
                    Some(failed) => failed,
                    None => envelope,
                };

                let mut failed_event =
                    WorkerMessageFailedEvent::new(envelope, &transport_name, Arc::clone(&e));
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

                // the strategy gets the envelope stamped by the listeners of the failed event, the retry listener included
                if let Some(strategy) = self.cooldown_strategy(&transport_name) {
                    strategy.record_failure(&transport_name, Some(&envelope), &e)?;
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

            if let Some(strategy) = self.cooldown_strategy(&transport_name) {
                strategy.record_success(&transport_name, &envelope)?;
            }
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
        let reservation = rate_limiter.reserve(1, None).map_err(limiter_error)?;
        // In PHP a signal interrupts the wait, and only the ones that stop
        // the worker end it. Nothing interrupts the sleep of a thread, so
        // the wait has steps that look for the stop.
        let is_stopped = self.should_stop();
        loop {
            let duration = reservation.get_wait_duration();
            // wait() can't sleep for less than a microsecond
            if 1e-6 > duration || (!is_stopped && self.should_stop()) {
                return Ok(());
            }
            if RATE_LIMIT_WAIT_STEP.as_secs_f64() < duration && !clock::is_mocked() {
                std::thread::sleep(RATE_LIMIT_WAIT_STEP);
            } else {
                reservation.wait();
            }
        }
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
            let transport_name = deferred_message.context.clone();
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

            let has_no_auto_ack = envelope.last(NoAutoAckStamp::CLASS).is_some();
            let mut state = lock(&self.0.state);
            if has_no_auto_ack {
                set_batch_receipt(&mut state.batch_receipts, &handler, receipt);
                state
                    .unacks
                    .get_or_insert_with(DeferredBatchMessageQueue::new)
                    .add(
                        handler,
                        transport_name,
                        envelope,
                        &deferred_message.acked,
                        now,
                    );
            } else {
                state
                    .acks
                    .push((transport_name, envelope, None, None, Some(receipt)));
            }
        }

        Ok(self.ack()? || flushed)
    }

    /// `stop()`.
    pub fn stop(&self) {
        self.info("Stopping worker.", self.transport_names_context());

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
