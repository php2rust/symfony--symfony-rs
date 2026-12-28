//! Port of Symfony\Component\Scheduler\Event\FailureEvent.php: a message
//! handler threw; a listener may ignore the error.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Event/FailureEvent.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Object;
use symfony_event_dispatcher_contracts::EventObject;

use crate::exception::Error;
use crate::generator::message_context::MessageContext;
use crate::schedule::Schedule;

/// `FailureEvent`.
#[derive(Debug)]
pub struct FailureEvent {
    schedule: Arc<Schedule>,
    message_context: MessageContext,
    message: Object,
    error: Error,
    should_ignore: bool,
}

impl FailureEvent {
    /// `FailureEvent::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\Event\\FailureEvent";

    /// `new FailureEvent($schedule, $messageContext, $message, $error)`.
    pub const fn new(
        schedule: Arc<Schedule>,
        message_context: MessageContext,
        message: Object,
        error: Error,
    ) -> Self {
        Self {
            schedule,
            message_context,
            message,
            error,
            should_ignore: false,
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

    /// `getError()`.
    pub const fn get_error(&self) -> &Error {
        &self.error
    }

    /// The error, taken back by `Scheduler::run()`.
    pub(crate) fn into_error(self) -> Error {
        self.error
    }

    /// `shouldIgnore($shouldIgnore)`: sets the flag when given, then
    /// returns it.
    pub const fn should_ignore(&mut self, should_ignore: Option<bool>) -> bool {
        if let Some(value) = should_ignore {
            self.should_ignore = value;
        }
        self.should_ignore
    }
}

impl EventObject for FailureEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }
}
