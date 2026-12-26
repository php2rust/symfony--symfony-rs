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
use crate::stamp::{DeduplicateStamp, ReceivedStamp, RedispatchStamp, Stamp, TrustStamp};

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
        let is_received = envelope.last(ReceivedStamp::CLASS).is_some();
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
            lock = Some(new_lock);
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

        if is_redispatch {
            // SendMessageMiddleware removes this stamp from the messages it sends, so a message that keeps it was handled in this process
            if envelope.last(RedispatchStamp::CLASS).is_some()
                && let Some(lock) = &lock
            {
                lock.release().map_err(LockThrowable::throwable)?;
            }
        } else if envelope.last(ReceivedStamp::CLASS).is_some()
            && !stamp.only_deduplicate_in_queue()
        {
            self.release(&stamp)?;
        }

        Ok(envelope)
    }
}
