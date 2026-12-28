//! Port of Symfony\Component\Scheduler\Event\PostRunEvent.php: after a
//! message ran, with what its handler returned.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Event/PostRunEvent.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, Value};
use symfony_event_dispatcher_contracts::EventObject;

use crate::generator::message_context::MessageContext;
use crate::schedule::Schedule;

/// `PostRunEvent`.
#[derive(Debug)]
pub struct PostRunEvent {
    schedule: Arc<Schedule>,
    message_context: MessageContext,
    message: Object,
    result: Value,
}

impl PostRunEvent {
    /// `PostRunEvent::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\Event\\PostRunEvent";

    /// `new PostRunEvent($schedule, $messageContext, $message, $result)`.
    pub const fn new(
        schedule: Arc<Schedule>,
        message_context: MessageContext,
        message: Object,
        result: Value,
    ) -> Self {
        Self {
            schedule,
            message_context,
            message,
            result,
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

    /// `getResult()`.
    pub const fn get_result(&self) -> &Value {
        &self.result
    }
}

impl EventObject for PostRunEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }
}
