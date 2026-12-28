//! Port of Symfony\Component\Messenger\Handler\RedispatchMessageHandler.php:
//! handles a [`RedispatchMessage`] by dispatching its message again on
//! the bus, to the transports the message names
//! (`TransportNamesStamp`), and returns what the last handler returned.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Handler/RedispatchMessageHandler.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_deprecation_contracts::trigger_deprecation;

use crate::exception::Result;
use crate::message_bus::MessageBusInterface;
use crate::redispatch_message::RedispatchMessage;
use crate::stamp::{HandledStamp, Stamp, TransportNamesStamp};

/// `RedispatchMessageHandler` (final), deprecated since Symfony 8.2:
/// dispatch the wrapped message with a `TransportNamesStamp` instead.
pub struct RedispatchMessageHandler {
    bus: Arc<dyn MessageBusInterface>,
}

impl RedispatchMessageHandler {
    /// `RedispatchMessageHandler::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Handler\\RedispatchMessageHandler";

    /// `new RedispatchMessageHandler($bus)`.
    #[must_use]
    pub fn new(bus: Arc<dyn MessageBusInterface>) -> Self {
        Self { bus }
    }

    /// `__invoke($message)`: `$envelope->last(HandledStamp::class)?->getResult()`.
    ///
    /// # Errors
    ///
    /// What the bus throws.
    pub fn invoke(&self, message: &RedispatchMessage) -> Result<Value> {
        trigger_deprecation(
            b"symfony/messenger",
            b"8.2",
            format!(
                "Dispatching a \"{}\" to a bus is deprecated, dispatch the message it wraps with a \"{}\" instead.",
                RedispatchMessage::CLASS,
                TransportNamesStamp::CLASS
            )
            .as_bytes(),
        );

        // no transport name means "use the senders configured for the
        // message" instead of "use no sender"
        let transport_names = message.transport_names.not_empty();
        let stamps = if transport_names.is_empty() {
            Vec::new()
        } else {
            vec![Arc::new(TransportNamesStamp::new(transport_names)) as Stamp]
        };
        let envelope = self.bus.dispatch(Arc::clone(&message.envelope), stamps)?;
        Ok(envelope
            .last_of::<HandledStamp>(HandledStamp::CLASS)
            .map_or(Value::Null, |handled| handled.get_result().clone()))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use php2rs_compatibility_tools::value::object::GenericObject;

    use super::*;
    use crate::envelope::Envelope;
    use crate::redispatch_message::TransportNames;

    /// A bus that keeps the transport names it was given and answers with
    /// a handled stamp, or none.
    struct Bus {
        result: Option<Value>,
        names: Mutex<Vec<String>>,
    }

    impl MessageBusInterface for Bus {
        fn dispatch(
            &self,
            message: php2rs_compatibility_tools::value::Object,
            stamps: Vec<Stamp>,
        ) -> Result<Envelope> {
            let envelope = Envelope::wrap(message, stamps);
            if let Some(names) = envelope.last_of::<TransportNamesStamp>(TransportNamesStamp::CLASS)
            {
                *self
                    .names
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) =
                    names.get_transport_names().clone();
            }
            Ok(match &self.result {
                Some(result) => {
                    envelope.with([Arc::new(HandledStamp::new(result.clone(), "h")) as Stamp])
                }
                None => envelope,
            })
        }
    }

    fn redispatch(result: Option<Value>, names: TransportNames) -> (Value, Vec<String>) {
        let bus = Arc::new(Bus {
            result,
            names: Mutex::new(Vec::new()),
        });
        let handler =
            RedispatchMessageHandler::new(Arc::clone(&bus) as Arc<dyn MessageBusInterface>);
        let message = RedispatchMessage::new(
            Arc::new(GenericObject::new(
                "App\\Message",
                php2rs_compatibility_tools::value::PhpArray::new(),
            )),
            names,
        );
        let value = handler.invoke(&message).unwrap_or(Value::Bool(false));
        let names = bus
            .names
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        (value, names)
    }

    #[test]
    fn returns_the_last_handled_result_and_sends_to_the_named_transports() {
        assert_eq!(
            (
                Value::from("done"),
                vec!["async".to_owned(), "audit".to_owned()]
            ),
            redispatch(
                Some(Value::from("done")),
                TransportNames::List(vec!["async".to_owned(), "audit".to_owned()])
            )
        );
    }

    #[test]
    fn returns_null_when_no_handler_ran() {
        assert_eq!(
            (Value::Null, vec!["async".to_owned()]),
            redispatch(None, TransportNames::Name("async".to_owned()))
        );
    }
}
