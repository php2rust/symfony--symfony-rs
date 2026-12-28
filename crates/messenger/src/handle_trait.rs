//! Port of Symfony\Component\Messenger\HandleTrait.php: dispatch a message
//! and return what its one handler returned.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger HandleTrait.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, Value};

use crate::exception::{ExceptionClass, MessengerException, Result};
use crate::message_bus::MessageBusInterface;
use crate::stamp::{HandledStamp, Stamp, stamp_as};

/// The trait's state in the class `class` that uses it: its
/// `$messageBus` property, unset when `None`.
#[derive(Clone)]
pub struct HandleTrait {
    class: String,
    message_bus: Option<Arc<dyn MessageBusInterface>>,
}

impl std::fmt::Debug for HandleTrait {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HandleTrait")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl HandleTrait {
    /// The trait in `class`, with its bus (or none yet).
    pub fn new(
        class: impl Into<String>,
        message_bus: Option<Arc<dyn MessageBusInterface>>,
    ) -> Self {
        Self {
            class: class.into(),
            message_bus,
        }
    }

    /// `handle($message, $stamps)`.
    ///
    /// # Errors
    ///
    /// A `LogicException` without a bus, or when the message was handled
    /// zero or several times; what the bus throws.
    #[track_caller]
    pub fn handle(&self, message: Object, stamps: Vec<Stamp>) -> Result<Value> {
        let logic =
            |message: String| Err(MessengerException::new(ExceptionClass::Logic, message).into());
        let Some(bus) = &self.message_bus else {
            return logic(format!(
                "You must provide a \"Symfony\\Component\\Messenger\\MessageBusInterface\" instance in the \"{}::$messageBus\" property, but that property has not been initialized yet.",
                self.class
            ));
        };
        let envelope = bus.dispatch(message, stamps)?;
        let handled: Vec<&HandledStamp> = envelope
            .all_of(HandledStamp::CLASS)
            .iter()
            .filter_map(stamp_as::<HandledStamp>)
            .collect();
        let message_type = envelope.message_class().to_owned();
        match handled.as_slice() {
            [] => logic(format!(
                "Message of type \"{message_type}\" was handled zero times. Exactly one handler is expected when using \"{}::handle()\".",
                self.class
            )),
            [one] => Ok(one.get_result().clone()),
            many => {
                let handlers: Vec<String> = many
                    .iter()
                    .map(|stamp| format!("\"{}\"", stamp.get_handler_name()))
                    .collect();
                logic(format!(
                    "Message of type \"{message_type}\" was handled multiple times. Only one handler is expected when using \"{}::handle()\", got {}: {}.",
                    self.class,
                    many.len(),
                    handlers.join(", ")
                ))
            }
        }
    }
}
