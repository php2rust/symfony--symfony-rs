//! Port of Symfony\Component\Mailer\DataCollector\MessageDataCollector.php
//! (feature `data-collector`): the profiler's view of the messages a
//! `MessageLoggerListener` logged.
//!
//! PHP keeps the listener's `MessageEvents` object, which the listener
//! fills; here the collector keeps the listener and reads its events when
//! it collects. In the profile's stored form each event is an object of
//! its class with its message (the message's `__serialize()` data), its
//! envelope's addresses, its transport and its flags.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer DataCollector/MessageDataCollector.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{DataCollector, DataCollectorInterface};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::profiler::collector::ProfiledCollector;
use symfony_mime::address::Address;

use crate::event::{MessageEvent, MessageEvents};
use crate::event_listener::message_logger_listener::MessageLoggerListener;

/// `final class MessageDataCollector extends DataCollector`.
#[derive(Clone, Default)]
pub struct MessageDataCollector {
    base: DataCollector,
    logger: Option<Arc<MessageLoggerListener>>,
    events: Option<MessageEvents>,
}

impl std::fmt::Debug for MessageDataCollector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MessageDataCollector")
            .field("events", &self.events)
            .finish_non_exhaustive()
    }
}

/// An address as a PHP object.
fn address_object(address: &Address) -> Value {
    let mut properties = PhpArray::new();
    properties.insert(
        "address",
        Value::from(PhpString::from(address.get_address())),
    );
    properties.insert("name", Value::from(PhpString::from(address.get_name())));
    Value::new_object(GenericObject::new(symfony_mime::address::CLASS, properties))
}

/// A `MessageEvent` as the profile stores it.
fn event_object(event: &MessageEvent) -> Value {
    let class = event.get_message().class();
    let message = {
        let mut message = event.get_message().lock();
        symfony_mime::serialization::serialize_message_data(&mut message)
            .map_or(Value::Null, |data| {
                Value::new_object(GenericObject::new(class, data))
            })
    };
    let envelope = {
        let envelope = event.get_envelope().lock();
        let mut properties = PhpArray::new();
        properties.insert(
            "sender",
            envelope
                .get_sender()
                .map_or(Value::Null, |a| address_object(&a)),
        );
        properties.insert(
            "recipients",
            Value::Array(PhpArray::list(
                envelope.get_recipients().iter().map(address_object),
            )),
        );
        Value::new_object(GenericObject::new(envelope.class(), properties))
    };
    let mut properties = PhpArray::new();
    properties.insert("message", message);
    properties.insert("envelope", envelope);
    properties.insert("transport", Value::from(event.get_transport()));
    properties.insert("queued", Value::Bool(event.is_queued()));
    properties.insert("rejected", Value::Bool(event.is_rejected()));
    Value::new_object(GenericObject::new(MessageEvent::CLASS, properties))
}

/// The `MessageEvents` object as the profile stores it.
fn events_object(events: &MessageEvents) -> Value {
    let mut transports = PhpArray::new();
    for transport in events.get_transports() {
        transports.insert(transport.as_str(), Value::Bool(true));
    }
    let mut properties = PhpArray::new();
    properties.insert(
        "events",
        Value::Array(PhpArray::list(
            events.get_events(None).into_iter().map(event_object),
        )),
    );
    properties.insert("transports", Value::Array(transports));
    Value::new_object(GenericObject::new(MessageEvents::CLASS, properties))
}

impl MessageDataCollector {
    /// `MessageDataCollector::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Mailer\\DataCollector\\MessageDataCollector";

    /// `new MessageDataCollector($logger)`.
    pub fn new(logger: Arc<MessageLoggerListener>) -> Self {
        Self {
            base: DataCollector::new(),
            logger: Some(logger),
            events: None,
        }
    }

    /// A collector made again from its `__serialize()` data (a profile
    /// read back from a storage): its events are not read back.
    pub fn from_serialized(data: &PhpArray) -> Self {
        let mut collector = Self::default();
        collector.base.unserialize(data);
        collector
    }

    /// `getEvents()`: the events collected, empty before `collect()`.
    pub fn get_events(&self) -> MessageEvents {
        self.events.clone().unwrap_or_default()
    }

    /// `base64Encode($data)`.
    pub fn base64_encode(data: &[u8]) -> String {
        php2rs_compatibility_tools::value::base64::encode(data)
    }
}

impl DataCollectorInterface for MessageDataCollector {
    fn collect(
        &mut self,
        _request: &Request,
        _response: &Response,
        _exception: Option<&Throwable>,
    ) {
        let events = self
            .logger
            .as_ref()
            .map_or_default(|logger| logger.get_events());
        let mut data = PhpArray::new();
        data.insert("events", events_object(&events));
        self.base.data = Value::Array(data);
        self.events = Some(events);
    }

    fn get_name(&self) -> String {
        "mailer".to_owned()
    }

    fn reset(&mut self) {
        self.base.data = Value::Array(PhpArray::new());
        self.events = None;
    }
}

impl ProfiledCollector for MessageDataCollector {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn template_methods(&self) -> Vec<&'static str> {
        vec!["getEvents", "base64Encode"]
    }

    /// `getEvents()` as the profiler's objects (from the stored data) and
    /// `base64Encode($data)`.
    fn call_template_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, php2rs_compatibility_tools::value::Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getevents" => {
                let stored = match &self.base.data {
                    Value::Array(data) => data
                        .get(&php2rs_compatibility_tools::value::Key::from("events"))
                        .cloned()
                        .unwrap_or_default(),
                    _ => Value::Null,
                };
                super::template_objects::events_value(&stored)
            }
            "base64encode" => {
                let data = arguments
                    .first()
                    .and_then(Value::to_php_string)
                    .unwrap_or_default();
                Value::from(Self::base64_encode(data.as_bytes()).as_str())
            }
            _ => return None,
        }))
    }

    fn serialize(&self) -> PhpArray {
        self.base.serialize()
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
