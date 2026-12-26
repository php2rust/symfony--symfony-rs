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
use crate::event::WorkerMessageFailedEvent;
use crate::exception::{LockThrowable, Result};
use crate::stamp::DeduplicateStamp;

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

    /// `onMessageFailed($event)`.
    ///
    /// # Errors
    ///
    /// What releasing the lock throws.
    pub fn on_message_failed(&self, event: &mut WorkerMessageFailedEvent) -> Result<()> {
        if event.will_retry() {
            return Ok(());
        }

        let Some(stamp) = event
            .get_envelope()
            .last_of::<DeduplicateStamp>(DeduplicateStamp::CLASS)
        else {
            return Ok(());
        };

        if stamp.only_deduplicate_in_queue() {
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
]);
