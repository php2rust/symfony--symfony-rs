//! Port of Symfony\Component\Messenger\Middleware\DeduplicateMiddleware.php:
//! drops a message whose `DeduplicateStamp` key is locked, and releases
//! the lock once the message is handled (feature `lock`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/DeduplicateMiddleware.php

use std::sync::Arc;

use symfony_lock::lock_factory::DEFAULT_TTL;
use symfony_lock::{LockFactory, LockInterface};

use super::{MiddlewareInterface, StackInterface};
use crate::Envelope;
use crate::exception::{LockThrowable, Result};
use crate::stamp::{
    BatchStamp, DeduplicateStamp, HandledStamp, OutboxStamp, ReceivedStamp, RedispatchStamp,
    SentStamp, Stamp, TrustStamp,
};

/// `DeduplicateMiddleware` (final).
#[derive(Debug)]
pub struct DeduplicateMiddleware {
    lock_factory: LockFactory,
}

impl DeduplicateMiddleware {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Middleware\\DeduplicateMiddleware";

    /// `new DeduplicateMiddleware($lockFactory)`.
    pub const fn new(lock_factory: LockFactory) -> Self {
        Self { lock_factory }
    }

    /// `$this->lockFactory->createLockFromKey($stamp->getKey())->release()`.
    fn release(&self, stamp: &DeduplicateStamp) -> Result<()> {
        self.lock_factory
            .create_lock_from_key(stamp.get_key().clone(), DEFAULT_TTL, true)
            .release()
            .map_err(LockThrowable::throwable)
    }
}

/// Whether the received message comes from the outbox of another transport.
fn is_stored_in_outbox(envelope: &Envelope, received_stamp: Option<&ReceivedStamp>) -> bool {
    envelope
        .last_of::<OutboxStamp>(OutboxStamp::CLASS)
        .is_some_and(|outbox| {
            received_stamp.is_some_and(|received| {
                outbox.get_transport_name() != received.get_transport_name()
            })
        })
}

impl MiddlewareInterface for DeduplicateMiddleware {
    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let Some(mut stamp) = envelope.last_of::<DeduplicateStamp>(DeduplicateStamp::CLASS) else {
            return stack.next().handle(envelope, stack);
        };

        let mut envelope = envelope;
        let mut lock = None;
        // the number of sent stamps of a message that its outbox stores
        let mut stored_sent_stamps = None;
        let received_stamp = envelope.last_of::<ReceivedStamp>(ReceivedStamp::CLASS);
        let is_received = received_stamp.is_some();
        let is_redispatch = is_received
            && envelope.last(RedispatchStamp::CLASS).is_some()
            && TrustStamp::last_is_trusted(&envelope);
        if !is_received || is_redispatch {
            // a Key keeps the token of the lock it acquired, so a stamp that
            // is dispatched again needs a new Key
            stamp = DeduplicateStamp::with_options(
                stamp.get_key().to_string(),
                stamp.get_ttl(),
                stamp.only_deduplicate_in_queue(),
            );
            envelope = envelope
                .without_all(DeduplicateStamp::CLASS)
                .with([Arc::new(stamp.clone()) as Stamp]);
            let new_lock = self.lock_factory.create_lock_from_key(
                stamp.get_key().clone(),
                stamp.get_ttl(),
                false,
            );
            if !new_lock.acquire(false).map_err(LockThrowable::throwable)? {
                return Ok(envelope);
            }
            lock = Some(Arc::new(new_lock));
        } else if is_stored_in_outbox(&envelope, received_stamp.as_ref()) {
            stored_sent_stamps = Some(envelope.all_of(SentStamp::CLASS).len());
        } else if stamp.only_deduplicate_in_queue() {
            self.release(&stamp)?;
        }

        let envelope = match stack.next().handle(envelope, stack) {
            Ok(envelope) => envelope,
            Err(e) => {
                if let Some(lock) = &lock {
                    // Preserve the original exception.
                    let _ = lock.release();
                }
                return Err(e);
            }
        };

        if let Some(lock) = &lock
            && let Some(batch_stamp) = envelope.last_of::<BatchStamp>(BatchStamp::CLASS)
        {
            let lock = Arc::clone(lock);
            batch_stamp.on_failure(move |_| lock.release().map_err(LockThrowable::throwable));
        }

        if is_redispatch {
            // SendMessageMiddleware removes this stamp from the messages it sends, so a message that keeps it was handled in this process
            if envelope.last(RedispatchStamp::CLASS).is_some()
                && let Some(lock) = &lock
            {
                lock.release().map_err(LockThrowable::throwable)?;
            }
        } else if let Some(sent_stamps) = stored_sent_stamps {
            // a message that the outbox forwarded still waits in its target transport
            if sent_stamps == envelope.all_of(SentStamp::CLASS).len() {
                self.release(&stamp)?;
            }
        } else if let Some(lock) = &lock
            && envelope.last(HandledStamp::CLASS).is_some()
            && envelope.last(SentStamp::CLASS).is_none()
        {
            lock.release().map_err(LockThrowable::throwable)?;
        } else if envelope.last(ReceivedStamp::CLASS).is_some()
            && !stamp.only_deduplicate_in_queue()
        {
            self.release(&stamp)?;
        }

        Ok(envelope)
    }
}
