//! Port of symfony/notifier DataCollector/NotificationDataCollector.php
//! (feature `data-collector`): the profiler's view of the notifications a
//! `NotificationLoggerListener` logged.
//!
//! PHP keeps the listener's `NotificationEvents` object; here the
//! collector keeps the listener and reads its events when it collects. In
//! the profile's stored form each event is an object of its class with its
//! message's class and transport, and its `queued` flag.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier DataCollector/NotificationDataCollector.php

use std::sync::Arc;

use php_value::object::GenericObject;
use php_value::{PhpArray, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{DataCollector, DataCollectorInterface};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::profiler::collector::ProfiledCollector;

use crate::event::{MessageEvent, NotificationEvents};
use crate::event_listener::NotificationLoggerListener;

/// `NotificationEvents::class`.
const NOTIFICATION_EVENTS: &str = "Symfony\\Component\\Notifier\\Event\\NotificationEvents";

/// `final class NotificationDataCollector extends DataCollector`.
#[derive(Clone, Default)]
pub struct NotificationDataCollector {
    base: DataCollector,
    logger: Option<Arc<NotificationLoggerListener>>,
    events: Option<NotificationEvents>,
}

impl std::fmt::Debug for NotificationDataCollector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NotificationDataCollector")
            .field("events", &self.events)
            .finish_non_exhaustive()
    }
}

/// A `MessageEvent` as the profile stores it.
fn event_object(event: &MessageEvent) -> Value {
    let message = event.get_message();
    let mut message_properties = message.properties();
    message_properties.insert(
        "transport",
        message.transport().map_or(Value::Null, Value::from),
    );
    let mut properties = PhpArray::new();
    properties.insert(
        "message",
        Value::new_object(GenericObject::new(message.class(), message_properties)),
    );
    properties.insert("queued", Value::Bool(event.is_queued()));
    Value::new_object(GenericObject::new(MessageEvent::CLASS, properties))
}

/// The `NotificationEvents` object as the profile stores it.
fn events_object(events: &NotificationEvents) -> Value {
    let mut transports = PhpArray::new();
    for transport in events.get_transports() {
        transports.insert(transport.as_str(), Value::Bool(true));
    }
    let mut properties = PhpArray::new();
    properties.insert(
        "events",
        Value::Array(PhpArray::list(
            events.get_events(None).iter().map(event_object),
        )),
    );
    properties.insert("transports", Value::Array(transports));
    Value::new_object(GenericObject::new(NOTIFICATION_EVENTS, properties))
}

impl NotificationDataCollector {
    /// `NotificationDataCollector::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\DataCollector\\NotificationDataCollector";

    /// `new NotificationDataCollector($logger)`.
    pub fn new(logger: Arc<NotificationLoggerListener>) -> Self {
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
    pub fn get_events(&self) -> NotificationEvents {
        self.events.clone().unwrap_or_default()
    }
}

impl DataCollectorInterface for NotificationDataCollector {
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
        "notifier".to_owned()
    }

    fn reset(&mut self) {
        self.base.data = Value::Array(PhpArray::new());
        self.events = None;
    }
}

impl ProfiledCollector for NotificationDataCollector {
    fn class(&self) -> &str {
        Self::CLASS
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
