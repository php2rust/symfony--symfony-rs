//! Port of Symfony\Component\Messenger\EventListener\ReleaseDeduplicationLockOnFailureListener.php:
//! releases the deduplication lock of a message that failed for good
//! (feature `lock`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger EventListener/ReleaseDeduplicationLockOnFailureListener.php

use symfony_lock::lock_factory::DEFAULT_TTL;
use symfony_lock::{LockFactory, LockInterface};

use super::{SendFailedMessageForRetryListener, subscriber};
use crate::Envelope;
use crate::event::{SyncMessageFailedEvent, WorkerMessageFailedEvent};
use crate::exception::{LockThrowable, Result};
use crate::stamp::{DeduplicateStamp, OutboxStamp};

/// `ReleaseDeduplicationLockOnFailureListener` (final).
#[derive(Debug, Clone)]
pub struct ReleaseDeduplicationLockOnFailureListener {
    lock_factory: LockFactory,
}

impl ReleaseDeduplicationLockOnFailureListener {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\EventListener\\ReleaseDeduplicationLockOnFailureListener";

    /// `new ReleaseDeduplicationLockOnFailureListener($lockFactory)`.
    pub const fn new(lock_factory: LockFactory) -> Self {
        Self { lock_factory }
    }

    /// `onMessageFailed($event)` with a `WorkerMessageFailedEvent`.
    ///
    /// # Errors
    ///
    /// What releasing the lock throws.
    pub fn on_message_failed(&self, event: &mut WorkerMessageFailedEvent) -> Result<()> {
        self.release(event.get_envelope(), event.will_retry())
    }

    /// `onMessageFailed($event)` with a `SyncMessageFailedEvent`.
    ///
    /// # Errors
    ///
    /// What releasing the lock throws.
    pub fn on_sync_message_failed(&self, event: &mut SyncMessageFailedEvent) -> Result<()> {
        self.release(event.get_envelope(), event.will_retry())
    }

    fn release(&self, envelope: &Envelope, will_retry: bool) -> Result<()> {
        if will_retry {
            return Ok(());
        }

        let Some(stamp) = envelope.last_of::<DeduplicateStamp>(DeduplicateStamp::CLASS) else {
            return Ok(());
        };

        // the lock is already released, except when the message could not be forwarded from its outbox
        if stamp.only_deduplicate_in_queue() && envelope.last(OutboxStamp::CLASS).is_none() {
            return Ok(());
        }

        self.lock_factory
            .create_lock_from_key(stamp.get_key().clone(), DEFAULT_TTL, true)
            .release()
            .map_err(LockThrowable::throwable)
    }
}

subscriber!(ReleaseDeduplicationLockOnFailureListener, ReleaseDeduplicationLockOnFailureListener::CLASS, [
    // must have lower priority than SendFailedMessageForRetryListener (100) so willRetry() is already set
    WorkerMessageFailedEvent => "onMessageFailed" => on_message_failed,
        keyed 0, before [], after [SendFailedMessageForRetryListener::CLASS];
    // a sync transport that has a failure transport doesn't throw
    SyncMessageFailedEvent => "onMessageFailed" => on_sync_message_failed;
]);
