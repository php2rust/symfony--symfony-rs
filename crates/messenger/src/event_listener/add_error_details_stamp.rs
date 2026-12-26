//! Port of Symfony\Component\Messenger\EventListener\AddErrorDetailsStampListener.php:
//! stamps a failed message with the details of its exception.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger EventListener/AddErrorDetailsStampListener.php

use std::sync::Arc;

use super::{SendFailedMessageForRetryListener, subscriber};
use crate::event::WorkerMessageFailedEvent;
use crate::stamp::{ErrorDetailsStamp, Stamp};

/// `AddErrorDetailsStampListener` (final).
#[derive(Debug, Default, Clone, Copy)]
pub struct AddErrorDetailsStampListener;

impl AddErrorDetailsStampListener {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\EventListener\\AddErrorDetailsStampListener";

    /// `new AddErrorDetailsStampListener()`.
    pub const fn new() -> Self {
        Self
    }

    /// `onMessageFailed($event)`.
    #[expect(
        clippy::unused_self,
        clippy::trivially_copy_pass_by_ref,
        reason = "the subscriber! macro calls listener methods on &self"
    )]
    pub fn on_message_failed(&self, event: &mut WorkerMessageFailedEvent) {
        let stamp = ErrorDetailsStamp::create(event.get_throwable());
        let previous_stamp = event
            .get_envelope()
            .last_of::<ErrorDetailsStamp>(ErrorDetailsStamp::CLASS);

        // Do not append duplicate information
        if previous_stamp.is_none_or(|previous| !previous.equals(Some(&stamp))) {
            event.add_stamps([Arc::new(stamp) as Stamp]);
        }
    }
}

subscriber!(AddErrorDetailsStampListener, AddErrorDetailsStampListener::CLASS, [
    // must have higher priority than SendFailedMessageForRetryListener
    WorkerMessageFailedEvent => "onMessageFailed" => on_message_failed,
        keyed 200, before [SendFailedMessageForRetryListener::CLASS], after [];
]);
