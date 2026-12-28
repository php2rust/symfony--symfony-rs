//! Port of Symfony\Component\Messenger\Transport\Sender\BatchCollector.php:
//! dispatches the messages of a batch, and defers sending them until the
//! batch is flushed.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Transport/Sender/BatchCollector.php

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use php2rs_compatibility_tools::value::{Key, Object};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use super::sender::{KeyedEnvelopes, Sender, Senders};
use crate::event::MessageSentToTransportsEvent;
use crate::exception::{
    BatchSendFailedException, Result, Throwable, WrappedList, downcast, from_dispatcher_error,
};
use crate::stamp::{BatchStamp, SentStamp, Stamp, stamp};
use crate::{Envelope, MessageBusInterface};

/// A message whose sending is deferred.
struct Pending {
    envelope: Envelope,
    senders: Senders,
    event_dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
}

#[derive(Default)]
struct State {
    closed: bool,
    next_id: usize,
    envelopes: BTreeMap<usize, Envelope>,
    pending: BTreeMap<usize, Pending>,
}

/// `BatchCollector` (final, internal).
pub struct BatchCollector {
    bus: Arc<dyn MessageBusInterface>,
    this: Weak<Self>,
    state: Mutex<State>,
}

impl fmt::Debug for BatchCollector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BatchCollector").finish_non_exhaustive()
    }
}

/// `$array[$key] ??= ...` of the exceptions: PHP's `+=`.
fn add_exception(exceptions: &mut WrappedList, key: Key, exception: Throwable) {
    if exceptions.iter().all(|(k, _)| *k != key) {
        exceptions.push((key, exception));
    }
}

fn key_of(index: usize) -> Key {
    Key::Int(i64::try_from(index).unwrap_or(i64::MAX))
}

fn index_of(key: &Key) -> Option<usize> {
    match key {
        Key::Int(index) => usize::try_from(*index).ok(),
        Key::Str(_) => None,
    }
}

impl BatchCollector {
    /// `new BatchCollector($bus)`.
    pub fn new(bus: Arc<dyn MessageBusInterface>) -> Arc<Self> {
        Arc::new_cyclic(|this| Self {
            bus,
            this: Weak::clone(this),
            state: Mutex::default(),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `defer($id, $envelope, $senders, $eventDispatcher)`.
    pub fn defer(
        &self,
        id: usize,
        envelope: &Envelope,
        senders: &Senders,
        event_dispatcher: Option<&Arc<dyn EventDispatcherInterface>>,
    ) -> bool {
        let mut state = self.state();
        if state.closed {
            return false;
        }

        state.pending.insert(
            id,
            Pending {
                envelope: envelope.clone(),
                senders: senders.clone(),
                event_dispatcher: event_dispatcher.map(Arc::clone),
            },
        );

        true
    }

    /// `close()`.
    pub fn close(&self) {
        self.state().closed = true;
    }

    /// `flush()`: sends the deferred messages, each sender getting all its
    /// messages at once. Gives the envelopes, in the order the messages
    /// were dispatched.
    ///
    /// # Errors
    ///
    /// A `BatchSendFailedException` when some messages could not be sent;
    /// what the event dispatcher throws.
    pub fn flush(&self) -> Result<Vec<Envelope>> {
        let mut envelopes: Vec<Envelope> = Vec::new();
        let mut pending: Vec<(usize, Pending)> = Vec::new();
        let mut batches: Vec<(String, Sender, Vec<usize>)> = Vec::new();
        {
            let mut state = self.state();
            let mut deferred = std::mem::take(&mut state.pending);
            // a message whose dispatch threw has an id but no envelope, so positions in the returned list are counted apart
            for (index, (id, envelope)) in state.envelopes.iter().enumerate() {
                let Some(message) = deferred.remove(id) else {
                    envelopes.push(envelope.clone());
                    continue;
                };
                envelopes.push(message.envelope.without_all(BatchStamp::CLASS));
                for (alias, sender) in &message.senders {
                    match batches
                        .iter_mut()
                        .find(|(a, s, _)| a == alias && Arc::ptr_eq(s, sender))
                    {
                        Some((_, _, indexes)) => indexes.push(index),
                        None => batches.push((alias.clone(), Arc::clone(sender), vec![index])),
                    }
                }
                pending.push((index, message));
            }
        }

        let mut exceptions = WrappedList::new();
        for (alias, sender, indexes) in batches {
            // like when sending a single message, a message that failed is not sent to its next transports
            let batch: KeyedEnvelopes = indexes
                .into_iter()
                .map(|index| (key_of(index), index))
                .filter(|(key, _)| exceptions.iter().all(|(k, _)| k != key))
                .map(|(key, index)| {
                    let sent = SentStamp::new(sender.class(), Some(alias.clone()));
                    (key, envelopes[index].with_stamp(sent))
                })
                .collect();
            if batch.is_empty() {
                continue;
            }

            let keys: Vec<Key> = batch.iter().map(|(key, _)| key.clone()).collect();
            let result = match sender.as_batch_sender() {
                Some(batch_sender) => batch_sender.send_batch(batch),
                None => send_one_by_one(&sender, batch),
            };
            let sent = match result {
                Ok(sent) => sent,
                Err(e) => {
                    if let Some(failed) = downcast::<BatchSendFailedException>(&e) {
                        for (key, exception) in failed.get_exceptions() {
                            add_exception(&mut exceptions, key.clone(), Arc::clone(exception));
                        }
                        failed.get_envelopes().to_vec()
                    } else {
                        for key in keys {
                            add_exception(&mut exceptions, key, Arc::clone(&e));
                        }
                        Vec::new()
                    }
                }
            };

            for (key, envelope) in sent {
                if let Some(slot) = index_of(&key).and_then(|index| envelopes.get_mut(index)) {
                    *slot = envelope;
                }
            }
        }

        for (index, message) in pending {
            if let Some(dispatcher) = &message.event_dispatcher
                && exceptions.iter().all(|(key, _)| *key != key_of(index))
            {
                let mut event =
                    MessageSentToTransportsEvent::new(envelopes[index].clone(), message.senders);
                dispatcher
                    .dispatch(&mut event, None)
                    .map_err(from_dispatcher_error)?;
            }
        }

        if !exceptions.is_empty() {
            exceptions.sort_by_key(|(key, _)| index_of(key));

            let sent = envelopes
                .into_iter()
                .enumerate()
                .map(|(index, envelope)| (key_of(index), envelope))
                .filter(|(key, _)| exceptions.iter().all(|(k, _)| k != key))
                .collect();
            return Err(BatchSendFailedException::new(sent, exceptions).into_throwable());
        }

        Ok(envelopes)
    }
}

/// `sendOneByOne($sender, $envelopes)`.
fn send_one_by_one(sender: &Sender, envelopes: KeyedEnvelopes) -> Result<KeyedEnvelopes> {
    let mut sent = KeyedEnvelopes::new();
    let mut remaining = envelopes.into_iter();
    while let Some((key, envelope)) = remaining.next() {
        match sender.send(envelope) {
            Ok(envelope) => sent.push((key, envelope)),
            Err(e) => {
                // the next messages are likely to fail the same way, like when the transport is down
                let exceptions = std::iter::once(key)
                    .chain(remaining.map(|(key, _)| key))
                    .map(|key| (key, Arc::clone(&e)))
                    .collect();
                return Err(BatchSendFailedException::new(sent, exceptions).into_throwable());
            }
        }
    }
    Ok(sent)
}

impl MessageBusInterface for BatchCollector {
    fn dispatch(&self, message: Object, mut stamps: Vec<Stamp>) -> Result<Envelope> {
        let collector = self.this.upgrade();
        let id = {
            let mut state = self.state();
            if state.closed {
                None
            } else {
                let id = state.next_id;
                state.next_id += 1;
                Some(id)
            }
        };
        let (Some(collector), Some(id)) = (collector, id) else {
            return self.bus.dispatch(message, stamps);
        };

        stamps.push(stamp(BatchStamp::new(collector, id)));
        let envelope = self.bus.dispatch(message, stamps).inspect_err(|_| {
            self.state().pending.remove(&id);
        })?;

        let envelope = envelope.without_all(BatchStamp::CLASS);
        self.state().envelopes.insert(id, envelope.clone());
        Ok(envelope)
    }
}
