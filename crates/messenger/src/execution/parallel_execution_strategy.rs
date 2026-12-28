//! Port of Symfony\Component\Messenger\Execution\ParallelExecutionStrategy.php
//! and PendingParallelExecutionRequest.php: runs messages on a pool of
//! workers, one message at a time per worker.
//!
//! PHP's workers are processes (`amphp/parallel`) that receive serialized
//! messages. Here they are threads: a message is shared, not copied, so
//! nothing has to be serializable, and what a handler changes in the state
//! of the process is seen by the other workers.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Execution/ParallelExecutionStrategy.php Execution/PendingParallelExecutionRequest.php

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use psr_log::{ContextValue, LoggerInterface, context};

use super::dispatch_task::{DispatchTask, TaskChannel, WorkerFactory};
use super::message::{
    DispatchEnvelopeMessage, FlushBatchHandlersMessage, HandledEnvelopeMessage, WorkerRequest,
    WorkerResponse,
};
use super::parallel_execution_failure_sanitizer::{decorate_failed_envelope, sanitize_error};
use super::{Force, MessageExecutionStrategyInterface, OnHandled};
use crate::Envelope;
use crate::exception::{Result, Throwable, ThrowableError, to_thrown};
use crate::stamp::{BusNameStamp, NON_SENDABLE_STAMP_INTERFACE, ReceivedStamp, Stamp, TrustStamp};

type ChannelId = u64;

/// `self::KEY_MODE_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeyMode {
    NonBatching,
    Batching,
}

/// The parent's end of `Amp\Sync\Channel`. What the worker sends arrives in
/// the [`Inbox`].
trait Channel: Send + Sync {
    /// `send($data)`: `None` tells the worker to stop.
    fn send(&self, request: Option<WorkerRequest>) -> Result<()>;
}

/// What a worker sent, or the failure of its channel.
enum ChannelEvent {
    Response(WorkerResponse),
    Closed(Throwable),
}

/// What the workers of a strategy sent and the strategy did not read yet.
#[derive(Default)]
struct Inbox {
    content: Mutex<InboxContent>,
    arrived: Condvar,
}

#[derive(Default)]
struct InboxContent {
    events: VecDeque<(ChannelId, ChannelEvent)>,
    /// `$this->taskFailures`.
    task_failures: Vec<(ChannelId, Throwable)>,
}

/// How long to wait for an event.
#[derive(Clone, Copy)]
enum Patience {
    None,
    Until(Instant),
    Forever,
}

impl Inbox {
    fn push(&self, channel_id: ChannelId, event: ChannelEvent) {
        lock(&self.content).events.push_back((channel_id, event));
        self.arrived.notify_all();
    }

    /// The next event of one of the channels.
    fn next(
        &self,
        channels: &BTreeSet<ChannelId>,
        patience: Patience,
    ) -> Option<(ChannelId, ChannelEvent)> {
        let mut content = lock(&self.content);
        loop {
            if let Some(at) = content
                .events
                .iter()
                .position(|(channel_id, _)| channels.contains(channel_id))
            {
                return content.events.remove(at);
            }
            content = match patience {
                Patience::None => return None,
                Patience::Until(deadline) => {
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return None;
                    }
                    self.arrived
                        .wait_timeout(content, left)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0
                }
                Patience::Forever => self
                    .arrived
                    .wait(content)
                    .unwrap_or_else(PoisonError::into_inner),
            };
        }
    }

    fn first_task_failure(&self) -> Option<ChannelId> {
        lock(&self.content).task_failures.first().map(|(id, _)| *id)
    }

    /// Forgets a channel, and gives the failure of its task.
    fn forget(&self, channel_id: ChannelId) -> Option<Throwable> {
        let mut content = lock(&self.content);
        content.events.retain(|(id, _)| *id != channel_id);
        let at = content
            .task_failures
            .iter()
            .position(|(id, _)| *id == channel_id)?;
        Some(content.task_failures.remove(at).1)
    }
}

/// `new ChannelException($message)` of `amphp/sync`.
fn channel_exception(message: &str) -> Throwable {
    crate::exception::thrown("Amp\\Sync\\ChannelException", message)
}

type Requests = Arc<Mutex<mpsc::Receiver<Option<WorkerRequest>>>>;

/// The channel to a worker thread. It also holds the worker's end: a
/// message sent while the worker ends waits in the channel, as in the
/// buffer of a socket, until the parent reads why the worker ended.
struct ThreadChannel {
    sender: mpsc::Sender<Option<WorkerRequest>>,
    _requests: Requests,
}

impl Channel for ThreadChannel {
    fn send(&self, request: Option<WorkerRequest>) -> Result<()> {
        self.sender
            .send(request)
            .map_err(|_| channel_exception("Channel source closed unexpectedly"))
    }
}

/// The end of the channel in the worker thread. It tells the parent when
/// the thread ends, also after a panic.
struct WorkerChannel {
    id: ChannelId,
    requests: Requests,
    inbox: Arc<Inbox>,
}

impl TaskChannel for WorkerChannel {
    fn receive(&self) -> Option<WorkerRequest> {
        lock(&self.requests).recv().ok().flatten()
    }

    fn send(&self, response: WorkerResponse) -> Result<()> {
        self.inbox.push(self.id, ChannelEvent::Response(response));
        Ok(())
    }
}

struct CloseOnDrop {
    id: ChannelId,
    inbox: Arc<Inbox>,
}

impl Drop for CloseOnDrop {
    fn drop(&mut self) {
        self.inbox.push(
            self.id,
            ChannelEvent::Closed(channel_exception("Channel source closed unexpectedly")),
        );
    }
}

/// `PendingParallelExecutionRequest`, with its completion callback.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the properties of the upstream class"
)]
struct PendingRequest {
    transport_name: String,
    envelope: Envelope,
    affinity_key: String,
    is_probe: bool,
    deferred: bool,
    on_handled: OnHandled,
}

/// `array{Envelope, string, callable}`.
struct HeldRequest {
    envelope: Envelope,
    transport_name: String,
    on_handled: OnHandled,
}

/// A PHP array by affinity key: it keeps the order of the insertions.
struct ByKey<V>(Vec<(String, V)>);

impl<V> Default for ByKey<V> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<V> ByKey<V> {
    fn get(&self, key: &str) -> Option<&V> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn set(&mut self, key: &str, value: V) {
        match self.0.iter_mut().find(|(k, _)| k == key) {
            Some(entry) => entry.1 = value,
            None => self.0.push((key.to_owned(), value)),
        }
    }

    fn remove(&mut self, key: &str) -> Option<V> {
        let at = self.0.iter().position(|(k, _)| k == key)?;
        Some(self.0.remove(at).1)
    }
}

#[derive(Default)]
struct State {
    next_request_id: u64,
    next_channel_id: ChannelId,
    pending_requests: BTreeMap<ChannelId, BTreeMap<u64, PendingRequest>>,
    channels: BTreeMap<ChannelId, Arc<dyn Channel>>,
    key_modes: HashMap<String, KeyMode>,
    /// Batching keys, each pinned to the channel that owns its batch.
    batching_key_affinities: ByKey<ChannelId>,
    busy_channels: BTreeSet<ChannelId>,
    /// The number of flushes that each worker did not answer yet.
    unanswered_flushes: BTreeMap<ChannelId, usize>,
    workers: BTreeMap<ChannelId, JoinHandle<()>>,
    // whether a key batches is only known once a handler defers, so the first message of an unknown key runs alone while the next messages of its key are held back: spreading its siblings across channels first would strand a batch on a worker that can never complete it
    // a probe holds only the messages of its own key, so the messages of other keys keep being consumed meanwhile
    /// The request id of the probe in flight, by affinity key.
    pending_probe_requests: HashMap<String, u64>,
    /// Messages held until the probe of their key completes.
    held_requests: ByKey<Vec<HeldRequest>>,
    releasing_held_requests: bool,
}

impl State {
    fn hold(&mut self, affinity_key: &str, request: HeldRequest) {
        match self
            .held_requests
            .0
            .iter_mut()
            .find(|(key, _)| key == affinity_key)
        {
            Some((_, requests)) => requests.push(request),
            None => self
                .held_requests
                .0
                .push((affinity_key.to_owned(), vec![request])),
        }
    }

    fn recompute_busy_channel(&mut self, channel_id: ChannelId) {
        // a deferred request sits in a batch instead of occupying the worker, so it leaves the
        // channel free to accept the next message of its key and let the batch fill up
        let is_busy = self
            .pending_requests
            .get(&channel_id)
            .is_some_and(|requests| requests.values().any(|request| !request.deferred));
        if is_busy {
            self.busy_channels.insert(channel_id);
        } else {
            self.busy_channels.remove(&channel_id);
        }
    }

    /// Ends the probe of a key when `request_id` is the one in flight.
    fn complete_probe(&mut self, is_probe: bool, affinity_key: &str, request_id: u64) -> bool {
        let is_completed =
            is_probe && self.pending_probe_requests.get(affinity_key) == Some(&request_id);
        if is_completed {
            self.pending_probe_requests.remove(affinity_key);
        }
        is_completed
    }

    /// The channels that `$this->receiveFutures` waits for.
    fn armed_channels(&self) -> BTreeSet<ChannelId> {
        self.pending_requests
            .keys()
            .filter(|channel_id| self.channels.contains_key(channel_id))
            .copied()
            .collect()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `ParallelExecutionStrategy` (final).
///
/// Batch handlers accumulate state in the worker that holds them, so all
/// messages sharing an affinity key (bus + transport + message class) must
/// reach that same worker. Such keys are therefore pinned to one channel
/// and process serially: their throughput scales with the number of
/// distinct batching keys in flight, not with the concurrency limit.
/// Non-batching keys are free to use any available worker.
pub struct ParallelExecutionStrategy {
    factory: WorkerFactory,
    concurrency_limit: usize,
    reset_interval: i64,
    memory_limit: Option<i64>,
    logger: Option<Arc<dyn LoggerInterface>>,
    inbox: Arc<Inbox>,
    state: Mutex<State>,
}

impl ParallelExecutionStrategy {
    /// `new ParallelExecutionStrategy($console, $concurrencyLimit,
    /// $resetInterval, $memoryLimit, $logger)`: `factory` boots the
    /// application of each worker, in place of the console entry point.
    pub fn new(
        factory: WorkerFactory,
        concurrency_limit: usize,
        reset_interval: i64,
        memory_limit: Option<i64>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            factory,
            concurrency_limit,
            reset_interval,
            memory_limit,
            logger,
            inbox: Arc::default(),
            state: Mutex::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    /// `getChannel($affinityKey, $keyMode)`.
    fn get_channel(
        &self,
        affinity_key: &str,
        key_mode: Option<KeyMode>,
    ) -> Result<(ChannelId, Arc<dyn Channel>)> {
        let mut state = self.state();
        let is_batching = key_mode == Some(KeyMode::Batching);
        // a pinned key goes back to its channel, which is what serializes batching keys; the pin is dropped only when the channel dies
        if let Some(id) = state.batching_key_affinities.get(affinity_key).copied()
            && let Some(channel) = state.channels.get(&id)
        {
            return Ok((id, Arc::clone(channel)));
        }

        // a worker that didn't answer its last flush may still run a batch, so the other free workers come first
        let free = |state: &State| {
            let mut free = state
                .channels
                .keys()
                .filter(|id| !state.busy_channels.contains(id))
                .copied()
                .collect::<Vec<_>>();
            free.sort_by_key(|id| state.unanswered_flushes.contains_key(id));
            free.first().copied()
        };
        let id = if state.channels.len() < self.concurrency_limit.max(1) {
            self.create_channel(&mut state)?
        } else {
            free(&state)
                .or_else(|| state.channels.keys().next().copied())
                .unwrap_or_default()
        };
        if is_batching {
            state.batching_key_affinities.set(affinity_key, id);
        }
        let channel = state
            .channels
            .get(&id)
            .map(Arc::clone)
            .ok_or_else(|| channel_exception("There is no channel."))?;
        drop(state);
        Ok((id, channel))
    }

    fn create_channel(&self, state: &mut State) -> Result<ChannelId> {
        state.next_channel_id += 1;
        let id = state.next_channel_id;
        let (sender, receiver) = mpsc::channel();
        let requests: Requests = Arc::new(Mutex::new(receiver));
        let channel = Arc::new(ThreadChannel {
            sender,
            _requests: Arc::clone(&requests),
        });
        let task = DispatchTask::new(
            Arc::clone(&self.factory),
            self.reset_interval,
            self.memory_limit,
        );
        let inbox = Arc::clone(&self.inbox);
        let logger = self.logger.clone();
        let worker = std::thread::Builder::new()
            .name(format!("messenger-worker-{id}"))
            .spawn(move || {
                let closing = CloseOnDrop {
                    id,
                    inbox: Arc::clone(&inbox),
                };
                let channel = Arc::new(WorkerChannel {
                    id,
                    requests,
                    inbox: Arc::clone(&inbox),
                });
                if let Err(e) = task.run(channel) {
                    if let Some(logger) = &logger {
                        logger.error(
                            "A parallel worker failed: {error}",
                            context([
                                (
                                    "error",
                                    ContextValue::Value(
                                        php2rs_compatibility_tools::value::Value::String(
                                            e.message(),
                                        ),
                                    ),
                                ),
                                (
                                    "exception",
                                    ContextValue::Exception(Arc::new(ThrowableError(Arc::clone(
                                        &e,
                                    )))),
                                ),
                            ]),
                        );
                    }
                    lock(&inbox.content).task_failures.push((id, e));
                }
                drop(closing);
            })
            .map_err(|e| crate::exception::thrown("RuntimeException", e.to_string()))?;
        state.workers.insert(id, worker);
        state.channels.insert(id, channel);
        Ok(id)
    }

    /// `drainReadyResponses($onHandled)`.
    fn drain_ready_responses(&self, on_handled: &OnHandled) -> Result<bool> {
        let mut handled = false;
        loop {
            let armed = self.state().armed_channels();
            let Some((channel_id, event)) = self.inbox.next(&armed, Patience::None) else {
                return Ok(handled);
            };
            handled |= self.handle_event(channel_id, event, on_handled)?;
        }
    }

    fn handle_event(
        &self,
        channel_id: ChannelId,
        event: ChannelEvent,
        on_handled: &OnHandled,
    ) -> Result<bool> {
        match event {
            ChannelEvent::Closed(error) => self.remove_channel(channel_id, on_handled, Some(error)),
            ChannelEvent::Response(response) => {
                self.handle_response(channel_id, response, on_handled)
            }
        }
    }

    /// `handleResponse($channelId, $response, $onHandled)`.
    fn handle_response(
        &self,
        channel_id: ChannelId,
        response: WorkerResponse,
        on_handled: &OnHandled,
    ) -> Result<bool> {
        match response {
            WorkerResponse::Stopped => {
                self.replace_channel(channel_id, on_handled)?;

                Ok(false)
            }
            WorkerResponse::Flushed(_) => {
                let mut state = self.state();
                if let Some(count) = state.unanswered_flushes.get_mut(&channel_id) {
                    *count -= 1;
                    if 0 == *count {
                        state.unanswered_flushes.remove(&channel_id);
                    }
                }

                Ok(false)
            }
            WorkerResponse::Deferred(response) => {
                self.handle_deferred(channel_id, response.request_id)
            }
            WorkerResponse::Handled(response) => {
                self.handle_handled(channel_id, response, on_handled)
            }
        }
    }

    fn handle_deferred(&self, channel_id: ChannelId, request_id: u64) -> Result<bool> {
        let mut state = self.state();
        let Some(request) = state
            .pending_requests
            .get_mut(&channel_id)
            .and_then(|requests| requests.get_mut(&request_id))
            .filter(|request| !request.deferred)
        else {
            return Ok(false);
        };

        // a deferred ack means a batch handler took the message: pin the key here for good
        request.deferred = true;
        let affinity_key = request.affinity_key.clone();
        let is_probe = request.is_probe;
        state
            .key_modes
            .insert(affinity_key.clone(), KeyMode::Batching);
        state.batching_key_affinities.set(&affinity_key, channel_id);
        state.recompute_busy_channel(channel_id);
        let probe_completed = state.complete_probe(is_probe, &affinity_key, request_id);
        drop(state);

        if probe_completed {
            self.release_held_requests(&affinity_key)?;
        }

        self.release_waiting_requests(channel_id)?;

        Ok(true)
    }

    fn handle_handled(
        &self,
        channel_id: ChannelId,
        response: HandledEnvelopeMessage,
        on_handled: &OnHandled,
    ) -> Result<bool> {
        let mut state = self.state();
        let Some(requests) = state.pending_requests.get_mut(&channel_id) else {
            return Ok(false);
        };
        let Some(request) = requests.remove(&response.request_id) else {
            return Ok(false);
        };
        if requests.is_empty() {
            state.pending_requests.remove(&channel_id);
        }
        state.recompute_busy_channel(channel_id);

        let probe_completed =
            state.complete_probe(request.is_probe, &request.affinity_key, response.request_id);
        state
            .key_modes
            .entry(request.affinity_key.clone())
            .or_insert(KeyMode::NonBatching);
        drop(state);

        // a transport needs its own instances to settle the message
        let mut stamps: Vec<Stamp> = Vec::new();
        for (class, handled_stamps) in response.envelope.all() {
            let sent = request.envelope.all_of(class);
            let is_kept = sent
                .first()
                .is_some_and(|stamp| stamp.instance_of(NON_SENDABLE_STAMP_INTERFACE));
            stamps.extend(if is_kept { sent } else { handled_stamps }.iter().cloned());
        }
        let mut handled_envelope =
            Envelope::wrap(Arc::clone(request.envelope.get_message()), stamps);
        let error = response.error.map(|error| {
            handled_envelope = decorate_failed_envelope(&handled_envelope);
            sanitize_error(&error, &handled_envelope)
        });

        complete_request(&request, on_handled, handled_envelope, error)?;

        if probe_completed {
            self.release_held_requests(&request.affinity_key)?;
        }

        self.release_waiting_requests(channel_id)?;

        Ok(true)
    }

    /// `removeChannel($channelId, $onHandled, $previous)`.
    fn remove_channel(
        &self,
        channel_id: ChannelId,
        on_handled: &OnHandled,
        previous: Option<Throwable>,
    ) -> Result<bool> {
        let previous = self.inbox.forget(channel_id).or(previous);
        let mut handled = false;
        let mut released_keys = Vec::new();
        let mut state = self.state();
        state.workers.remove(&channel_id);
        state.channels.remove(&channel_id);
        state.busy_channels.remove(&channel_id);
        state.unanswered_flushes.remove(&channel_id);
        let requests = state
            .pending_requests
            .remove(&channel_id)
            .unwrap_or_default();

        state.batching_key_affinities.0.retain(|(key, id)| {
            let is_kept = *id != channel_id;
            if !is_kept {
                released_keys.push(key.clone());
            }
            is_kept
        });
        drop(state);

        for (request_id, request) in requests {
            if self
                .state()
                .complete_probe(request.is_probe, &request.affinity_key, request_id)
            {
                released_keys.push(request.affinity_key.clone());
            }
            let mut error = php2rs_compatibility_tools::value::Thrown::new(
                "RuntimeException",
                "The parallel worker stopped before returning a result.",
                0,
            );
            error.previous = previous.as_ref().map(|e| Box::new(to_thrown(e)));
            let envelope = request.envelope.clone();
            complete_request(&request, on_handled, envelope, Some(Arc::new(error)))?;
            handled = true;
        }

        // the messages held by a settled probe get another chance: the next message of their key probes again
        // the messages that waited for this worker go to another one
        for affinity_key in released_keys {
            self.release_held_requests(&affinity_key)?;
        }

        Ok(handled)
    }

    /// `replaceChannel($channelId, $onHandled)`: sends the messages that a
    /// worker did not read to another worker, once that worker stopped on
    /// its memory limit.
    fn replace_channel(&self, channel_id: ChannelId, on_handled: &OnHandled) -> Result<()> {
        let mut state = self.state();
        let requests = state
            .pending_requests
            .remove(&channel_id)
            .unwrap_or_default();
        let mut waiting_requests = Vec::new();

        // the messages that wait for this worker go after the ones that it did not read
        let keys: Vec<String> = state
            .batching_key_affinities
            .0
            .iter()
            .filter(|(_, id)| *id == channel_id)
            .map(|(key, _)| key.clone())
            .collect();
        for key in keys {
            waiting_requests.extend(state.held_requests.remove(&key).unwrap_or_default());
        }
        drop(state);

        self.remove_channel(channel_id, on_handled, None)?;

        for (request_id, request) in requests {
            // the re-executed probe of this key will register itself again
            self.state()
                .complete_probe(request.is_probe, &request.affinity_key, request_id);

            self.execute(
                request.envelope,
                &request.transport_name,
                &request.on_handled,
            )?;
        }

        self.execute_all(waiting_requests)
    }

    fn execute_all(&self, requests: Vec<HeldRequest>) -> Result<()> {
        for request in requests {
            self.execute(
                request.envelope,
                &request.transport_name,
                &request.on_handled,
            )?;
        }
        Ok(())
    }

    fn release_held_requests(&self, affinity_key: &str) -> Result<()> {
        let held = self.state().held_requests.remove(affinity_key);
        self.execute_all(held.unwrap_or_default())
    }

    /// `releaseWaitingRequests($channelId)`: sends the messages of the
    /// batching keys of a worker once that worker is free.
    fn release_waiting_requests(&self, channel_id: ChannelId) -> Result<()> {
        let keys: Vec<String> = self
            .state()
            .held_requests
            .0
            .iter()
            .map(|(key, _)| key.clone())
            .collect();
        for key in keys {
            let state = self.state();
            if state.busy_channels.contains(&channel_id) {
                return Ok(());
            }
            let is_pinned = state.batching_key_affinities.get(&key) == Some(&channel_id);
            drop(state);

            if is_pinned {
                self.release_held_requests(&key)?;
            }
        }
        Ok(())
    }

    fn release_all_held_requests(&self) -> Result<bool> {
        let mut state = self.state();
        let held = std::mem::take(&mut state.held_requests);
        if held.0.is_empty() {
            return Ok(false);
        }
        state.releasing_held_requests = true;
        drop(state);

        let mut result = Ok(());
        for (_, requests) in held.0 {
            result = self.execute_all(requests);
            if result.is_err() {
                break;
            }
        }
        self.state().releasing_held_requests = false;
        result.map(|()| true)
    }

    /// `sendFlush($channelId, $channel, $force, $onHandled)`: sends a flush
    /// to a worker, and removes that worker when the send fails.
    fn send_flush(
        &self,
        channel_id: ChannelId,
        force: Force,
        on_handled: &OnHandled,
    ) -> Result<bool> {
        let Some(channel) = self.state().channels.get(&channel_id).map(Arc::clone) else {
            return Ok(false);
        };
        let flush = WorkerRequest::Flush(FlushBatchHandlersMessage { force });
        // counted first: the answer can arrive at any time
        *self
            .state()
            .unanswered_flushes
            .entry(channel_id)
            .or_default() += 1;
        match channel.send(Some(flush)) {
            Ok(()) => Ok(false),
            Err(e) => self.remove_closed_channel(channel_id, on_handled, Some(e)),
        }
    }

    /// Removes the channel of a worker that ended. The outcomes that the
    /// worker sent before its end come first: a thread ends at once, so
    /// they are often still unread, and their messages did not fail.
    fn remove_closed_channel(
        &self,
        channel_id: ChannelId,
        on_handled: &OnHandled,
        previous: Option<Throwable>,
    ) -> Result<bool> {
        let mut handled = false;
        // a worker that stopped is replaced, which removes its channel
        while self.state().armed_channels().contains(&channel_id) {
            let channels = BTreeSet::from([channel_id]);
            match self.inbox.next(&channels, Patience::None) {
                Some((_, ChannelEvent::Response(response))) => {
                    handled |= self.handle_response(channel_id, response, on_handled)?;
                }
                Some((_, ChannelEvent::Closed(_))) | None => break,
            }
        }
        Ok(self.remove_channel(channel_id, on_handled, previous)? || handled)
    }

    /// `removeFailedChannels($onHandled)`: settles the requests of the
    /// workers whose task failed, then removes these workers so that new
    /// ones get the next messages.
    fn remove_failed_channels(&self, on_handled: &OnHandled) -> Result<()> {
        // replacing a worker settles the other failed ones, so the next failure is read after each worker
        while let Some(channel_id) = self.inbox.first_task_failure() {
            self.remove_closed_channel(channel_id, on_handled, None)?;
        }
        Ok(())
    }

    /// Sends a message to a worker: `Err` is a failure of this message.
    fn send(
        &self,
        affinity_key: &str,
        key_mode: Option<KeyMode>,
        message: DispatchEnvelopeMessage,
        on_handled: &OnHandled,
    ) -> Result<Result<ChannelId>> {
        let (channel_id, channel) = match self.get_channel(affinity_key, key_mode) {
            Ok(channel) => channel,
            Err(e) => return Ok(Err(e)),
        };
        let Err(e) = channel.send(Some(WorkerRequest::Dispatch(message.clone()))) else {
            return Ok(Ok(channel_id));
        };

        // settling the requests of a dead worker failed: that is not a failure of this message
        self.remove_closed_channel(channel_id, on_handled, Some(e))?;

        let (channel_id, channel) = match self.get_channel(affinity_key, key_mode) {
            Ok(channel) => channel,
            Err(e) => return Ok(Err(e)),
        };
        Ok(channel
            .send(Some(WorkerRequest::Dispatch(message)))
            .map(|()| channel_id))
    }
}

/// `getAffinityKey($envelope)`.
fn affinity_key(envelope: &Envelope) -> String {
    let bus_name = envelope
        .last_of::<BusNameStamp>(BusNameStamp::CLASS)
        .map_or_else(
            || "message.bus".to_owned(),
            |stamp| stamp.get_bus_name().to_owned(),
        );
    let transport_name = envelope
        .last_of::<ReceivedStamp>(ReceivedStamp::CLASS)
        .map_or_else(String::new, |stamp| stamp.get_transport_name().to_owned());
    format!("{bus_name}|{transport_name}|{}", envelope.message_class())
}

/// `completeRequest($request, $onHandled, $envelope, $e)`.
fn complete_request(
    request: &PendingRequest,
    on_handled: &OnHandled,
    envelope: Envelope,
    e: Option<Throwable>,
) -> Result<()> {
    let on_handled = match (on_handled, &request.on_handled) {
        (OnHandled::Callback(_), completion @ OnHandled::Callback(_)) => completion,
        _ => on_handled,
    };

    let acked = Arc::new(AtomicBool::new(false));
    on_handled.call(envelope, &request.transport_name, &acked, e)
}

impl MessageExecutionStrategyInterface for ParallelExecutionStrategy {
    fn execute(
        &self,
        envelope: Envelope,
        transport_name: &str,
        on_handled: &OnHandled,
    ) -> Result<()> {
        self.remove_failed_channels(on_handled)?;

        let affinity_key = affinity_key(&envelope);
        let mut state = self.state();
        let releasing = state.releasing_held_requests;
        let held = || HeldRequest {
            envelope: envelope.clone(),
            transport_name: transport_name.to_owned(),
            on_handled: on_handled.clone(),
        };
        let is_pinned_busy = state
            .batching_key_affinities
            .get(&affinity_key)
            .is_some_and(|channel_id| state.busy_channels.contains(channel_id));
        if !releasing && is_pinned_busy {
            // a busy worker doesn't read its channel, so the messages of its batching keys wait here until the worker is free
            state.hold(&affinity_key, held());
            drop(state);
            self.drain_ready_responses(on_handled)?;

            return Ok(());
        }

        let key_mode = state.key_modes.get(&affinity_key).copied();
        let is_probed = state.pending_probe_requests.contains_key(&affinity_key);
        if !releasing && key_mode.is_none() && is_probed {
            // a probe is learning whether this key batches: the message joins its siblings and is dispatched when the probe completes
            state.hold(&affinity_key, held());

            return Ok(());
        }

        state.next_request_id += 1;
        let request_id = state.next_request_id;
        drop(state);

        let is_probe = key_mode.is_none() && !is_probed;
        let message = DispatchEnvelopeMessage {
            request_id,
            envelope: envelope.clone(),
            trusted: TrustStamp::last_is_trusted(&envelope),
        };
        let channel_id = match self.send(&affinity_key, key_mode, message, on_handled)? {
            Ok(channel_id) => channel_id,
            Err(e) => {
                let acked = Arc::new(AtomicBool::new(false));
                return on_handled.call(envelope, transport_name, &acked, Some(e));
            }
        };

        let mut state = self.state();
        if is_probe {
            state
                .pending_probe_requests
                .insert(affinity_key.clone(), request_id);
        }
        state
            .pending_requests
            .entry(channel_id)
            .or_default()
            .insert(
                request_id,
                PendingRequest {
                    transport_name: transport_name.to_owned(),
                    envelope,
                    affinity_key,
                    is_probe,
                    deferred: false,
                    on_handled: on_handled.clone(),
                },
            );
        state.busy_channels.insert(channel_id);
        drop(state);

        self.drain_ready_responses(on_handled)?;
        Ok(())
    }

    fn should_pause_consumption(&self) -> bool {
        let state = self.state();
        let held: usize = state
            .held_requests
            .0
            .iter()
            .map(|(_, requests)| requests.len())
            .sum();
        // held messages occupy the slot of the worker they wait for, like busy ones do
        state.busy_channels.len() + held >= self.concurrency_limit
    }

    fn wait(&self, on_handled: &OnHandled, timeout: Option<f64>) -> Result<bool> {
        let deadline = timeout.map(|timeout| {
            Instant::now()
                .checked_add(Duration::try_from_secs_f64(timeout).unwrap_or_default())
                .unwrap_or_else(Instant::now)
        });

        loop {
            let armed = self.state().armed_channels();
            if armed.is_empty() || deadline.is_some_and(|deadline| deadline <= Instant::now()) {
                return Ok(false);
            }
            let patience = deadline.map_or(Patience::Forever, Patience::Until);
            let Some((channel_id, event)) = self.inbox.next(&armed, patience) else {
                return Ok(false);
            };

            let is_closed = matches!(event, ChannelEvent::Closed(_));
            let handled = self.handle_event(channel_id, event, on_handled)?;
            if handled || is_closed {
                return Ok(handled);
            }
        }
    }

    fn flush(&self, on_handled: &OnHandled, force: Force) -> Result<bool> {
        let is_forced = force == Force::Bool(true);
        let mut handled = self.drain_ready_responses(on_handled)?;

        if is_forced {
            // a worker that stops must not strand the held messages
            handled |= self.release_all_held_requests()?;
        }

        let channels = self.state().armed_channels();
        if channels.is_empty() {
            return Ok(handled);
        }

        for channel_id in channels {
            let state = self.state();
            // a worker inside a handler, or inside the previous flush, does not read its channel: it gets the next flush once it is free, which is the earliest it could act on one anyway
            let is_skipped = !state.pending_requests.contains_key(&channel_id)
                || (!is_forced
                    && (state.busy_channels.contains(&channel_id)
                        || state.unanswered_flushes.contains_key(&channel_id)));
            drop(state);
            if !is_skipped {
                handled |= self.send_flush(channel_id, force, on_handled)?;
            }
        }

        handled |= self.drain_ready_responses(on_handled)?;

        if is_forced {
            loop {
                let state = self.state();
                if state.pending_requests.is_empty() {
                    break;
                }
                // a message that reached a worker after its forced flush needs another flush, for example a message that a stopped worker did not read
                let mut channels = state.armed_channels();
                channels.retain(|id| !state.unanswered_flushes.contains_key(id));
                drop(state);
                for channel_id in channels {
                    handled |= self.send_flush(channel_id, force, on_handled)?;
                }
                handled |= self.wait(on_handled, None)?;
            }
        }

        Ok(handled)
    }

    fn shutdown(&self) {
        let mut state = self.state();
        let channels = std::mem::take(&mut state.channels);
        let workers = std::mem::take(&mut state.workers);
        state.unanswered_flushes.clear();
        drop(state);

        for channel in channels.values() {
            // a worker that is gone already has nothing to stop
            drop(channel.send(None));
        }
        for worker in workers.into_values() {
            drop(worker.join());
        }
        for channel_id in channels.keys() {
            drop(self.inbox.forget(*channel_id));
        }
    }
}
