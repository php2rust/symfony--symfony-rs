//! Port of Symfony\Component\Scheduler\Event\PreRunEvent.php: before a
//! message runs; a listener may cancel it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Event/PreRunEvent.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Object;
use symfony_event_dispatcher_contracts::EventObject;

use crate::generator::message_context::MessageContext;
use crate::schedule::Schedule;

/// `PreRunEvent`.
#[derive(Debug)]
pub struct PreRunEvent {
    schedule: Arc<Schedule>,
    message_context: MessageContext,
    message: Object,
    should_cancel: bool,
}

impl PreRunEvent {
    /// `PreRunEvent::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\Event\\PreRunEvent";

    /// `new PreRunEvent($schedule, $messageContext, $message)`.
    pub const fn new(
        schedule: Arc<Schedule>,
        message_context: MessageContext,
        message: Object,
    ) -> Self {
        Self {
            schedule,
            message_context,
            message,
            should_cancel: false,
        }
    }

    /// `getMessageContext()`.
    pub const fn get_message_context(&self) -> &MessageContext {
        &self.message_context
    }

    /// `getSchedule()`.
    pub const fn get_schedule(&self) -> &Arc<Schedule> {
        &self.schedule
    }

    /// `getMessage()`.
    pub const fn get_message(&self) -> &Object {
        &self.message
    }

    /// `shouldCancel($shouldCancel)`: sets the flag when given, then
    /// returns it.
    pub const fn should_cancel(&mut self, should_cancel: Option<bool>) -> bool {
        if let Some(value) = should_cancel {
            self.should_cancel = value;
        }
        self.should_cancel
    }
}

impl EventObject for PreRunEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }
}
