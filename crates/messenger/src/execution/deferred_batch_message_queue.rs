//! Port of Symfony\Component\Messenger\Execution\DeferredBatchMessageQueue.php
//! and Execution\Message\DeferredBatchMessage.php: the messages that wait
//! for their batch handler to flush.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Execution/DeferredBatchMessageQueue.php Execution/Message/DeferredBatchMessage.php

use std::any::Any;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::{AckEntry, Acked, Batch, key_name, wrapped_push, wrapped_set};
use crate::Envelope;
use crate::exception::{HandlerFailedException, WrappedExceptions, WrappedList, downcast};
use crate::stamp::{HandledStamp, NoAutoAckStamp, Stamp, stamp_as};

/// The object a deferred message is filed under (its batch handler);
/// identity is the allocation, as for `\SplObjectStorage`.
pub type BatchKey = Arc<dyn Any + Send + Sync>;

/// `DeferredBatchMessage`.
#[derive(Debug, Clone)]
pub struct DeferredBatchMessage<C = String> {
    /// The transport name, or the request id in a parallel worker.
    pub context: C,
    pub envelope: Envelope,
    pub acked: Acked,
    pub queued_at: f64,
}

impl<C> DeferredBatchMessage<C> {
    /// `new DeferredBatchMessage($context, $envelope, $acked, $queuedAt)`.
    pub fn new(context: impl Into<C>, envelope: Envelope, acked: &Acked, queued_at: f64) -> Self {
        Self {
            context: context.into(),
            envelope,
            acked: Arc::clone(acked),
            queued_at,
        }
    }

    /// `$deferredMessage->acked` (read through the reference).
    pub fn is_acked(&self) -> bool {
        self.acked.load(Ordering::SeqCst)
    }
}

/// The deferred messages by batch handler, in insertion order.
pub type DeferredBatchMessages<C = String> = Vec<(BatchKey, DeferredBatchMessage<C>)>;

/// `DeferredBatchMessageQueue`.
#[derive(Debug)]
pub struct DeferredBatchMessageQueue<C = String> {
    messages: Option<DeferredBatchMessages<C>>,
}

impl<C> Default for DeferredBatchMessageQueue<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C> DeferredBatchMessageQueue<C> {
    /// `new DeferredBatchMessageQueue()`.
    pub const fn new() -> Self {
        Self { messages: None }
    }

    /// `hasPending()`.
    pub const fn has_pending(&self) -> bool {
        self.messages.is_some()
    }

    /// `add($batchHandler, $context, $envelope, $acked, $queuedAt)`.
    pub fn add(
        &mut self,
        batch_handler: BatchKey,
        context: impl Into<C>,
        envelope: Envelope,
        acked: &Acked,
        queued_at: f64,
    ) {
        let message = DeferredBatchMessage::new(context, envelope, acked, queued_at);
        let messages = self.messages.get_or_insert_with(Vec::new);
        match messages
            .iter_mut()
            .find(|(handler, _)| Arc::ptr_eq(handler, &batch_handler))
        {
            Some(entry) => entry.1 = message,
            None => messages.push((batch_handler, message)),
        }
    }

    /// `popFlushable($force, $now)`: everything for `true` or `false`; for
    /// a float, the messages queued at least that long ago.
    pub fn pop_flushable(&mut self, force: super::Force, now: f64) -> DeferredBatchMessages<C> {
        let Some(messages) = self.messages.take() else {
            return Vec::new();
        };
        let super::Force::After(idle) = force else {
            return messages;
        };
        let (flushable, remaining): (Vec<_>, Vec<_>) = messages
            .into_iter()
            .partition(|(_, message)| idle <= now - message.queued_at);
        self.messages = (!remaining.is_empty()).then_some(remaining);
        flushable
    }
}

/// `DeferredBatchMessageQueue::combineAcks($batch, $acks)`: joins the acks
/// of a message's handlers; `None` (and the batch kept) while some batch
/// handler has not reported yet.
pub fn combine_acks(batch: &mut Batch, acks: Vec<AckEntry>) -> Option<AckEntry> {
    let (envelope, mut received) = batch.take()?;
    received.extend(acks);

    let mut pending: Vec<String> = Vec::new();
    let mut handled_stamps: Vec<(String, Stamp)> = Vec::new();
    for stamp in envelope.all_of(HandledStamp::CLASS) {
        if let Some(handled) = stamp_as::<HandledStamp>(stamp) {
            set_stamp(&mut handled_stamps, handled.get_handler_name(), stamp);
        }
    }
    for stamp in envelope.all_of(NoAutoAckStamp::CLASS) {
        if let Some(no_auto_ack) = stamp_as::<NoAutoAckStamp>(stamp) {
            let name = no_auto_ack.get_handler_descriptor().get_name();
            if !pending.contains(&name) {
                pending.push(name.clone());
            }
            handled_stamps.retain(|(n, _)| *n != name);
        }
    }

    let mut exceptions = WrappedList::new();
    for (_, ack_envelope, e) in &received {
        if let Some(failed) = e
            .as_ref()
            .and_then(|e| downcast::<HandlerFailedException>(e))
        {
            for (name, exception) in failed.exceptions() {
                let handler = key_name(name);
                pending.retain(|n| *n != handler);
                wrapped_set(&mut exceptions, name.clone(), Arc::clone(exception));
            }
        } else if let Some(e) = e {
            // an error that isn't tied to a batch handler gives the message its outcome
            pending.clear();
            wrapped_push(&mut exceptions, Arc::clone(e));
        } else if let Some(stamp) = ack_envelope.last(HandledStamp::CLASS)
            && let Some(handled) = stamp_as::<HandledStamp>(&stamp)
        {
            let name = handled.get_handler_name().to_owned();
            pending.retain(|n| *n != name);
            set_stamp(&mut handled_stamps, &name, &stamp);
        }
    }

    if !pending.is_empty() {
        *batch = Some((envelope, received));
        return None;
    }

    if received.len() == 1 {
        return received.into_iter().next();
    }

    let envelope = envelope
        .without_all(NoAutoAckStamp::CLASS)
        .without_all(HandledStamp::CLASS)
        .with(handled_stamps.into_iter().map(|(_, stamp)| stamp));
    let transport_name = received[0].0.clone();
    let e = (!exceptions.is_empty())
        .then(|| HandlerFailedException::new(envelope.clone(), exceptions).into_throwable());
    Some((transport_name, envelope, e))
}

/// `$handledStamps[$name] = $stamp`.
fn set_stamp(stamps: &mut Vec<(String, Stamp)>, name: &str, stamp: &Stamp) {
    match stamps.iter_mut().find(|(n, _)| n == name) {
        Some(entry) => entry.1 = Arc::clone(stamp),
        None => stamps.push((name.to_owned(), Arc::clone(stamp))),
    }
}
