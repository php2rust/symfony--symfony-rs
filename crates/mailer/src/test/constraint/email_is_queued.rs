//! Port of Symfony\Component\Mailer\Test\Constraint\EmailIsQueued.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Test/Constraint/EmailIsQueued.php

use super::Constraint;
use crate::event::MessageEvent;

/// `final class EmailIsQueued extends Constraint`.
#[derive(Debug, Clone, Copy, Default)]
pub struct EmailIsQueued;

impl Constraint<MessageEvent> for EmailIsQueued {
    fn to_string(&self) -> String {
        "is queued".to_owned()
    }

    fn matches(&self, event: &MessageEvent) -> bool {
        event.is_queued()
    }

    fn failure_description(&self, _event: &MessageEvent) -> String {
        format!("the Email {}", self.to_string())
    }
}
