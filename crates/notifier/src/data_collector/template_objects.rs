//! The objects the profiler's notifier panel
//! (`@WebProfiler/Collector/notifier.html.twig`) reads from
//! `NotificationDataCollector::getEvents()`: the `NotificationEvents`,
//! each `MessageEvent`, its message, and the message's options and
//! notification, with the PHP methods the panel calls.
//!
//! They are made from the collector's stored data (the profile's form),
//! so a live collector and one read back from a storage give the same.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};

use super::NOTIFICATION_EVENTS;
use crate::event::MessageEvent;

/// `$object->$name` of a stored object; `None` when it has none.
fn property(value: &Value, name: &str) -> Option<Value> {
    value
        .as_object()?
        .properties()
        .get(&Key::from(name))
        .cloned()
}

/// `(string) $value`.
fn text(value: &Value) -> PhpString {
    value.to_php_string().unwrap_or_default()
}

fn list(values: impl IntoIterator<Item = Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

/// The class of a stored object, also when `unserialize()` did not know
/// it.
fn class_of(value: &Value) -> String {
    property(value, "__PHP_Incomplete_Class_Name").map_or_else(
        || {
            value
                .as_object()
                .map_or_default(|object| object.class().to_owned())
        },
        |class| text(&class).to_string_lossy().into_owned(),
    )
}

/// The `NotificationEvents` of the collector's stored data (`events`).
pub(super) fn events_value(stored: &Value) -> Value {
    Value::new_object(EventsObject {
        events: match property(stored, "events") {
            Some(Value::Array(events)) => events.values().cloned().collect(),
            _ => Vec::new(),
        },
        transports: match property(stored, "transports") {
            Some(Value::Array(transports)) => transports.keys().cloned().collect(),
            _ => Vec::new(),
        },
    })
}

/// `NotificationEvents`, over the stored events.
#[derive(Debug)]
struct EventsObject {
    events: Vec<Value>,
    transports: Vec<Key>,
}

impl EventsObject {
    /// The stored events of the transport `$name` (all for null).
    fn of(&self, arguments: &[Value]) -> impl Iterator<Item = &Value> {
        let name = arguments.first().filter(|name| !name.is_null()).map(text);
        self.events.iter().filter(move |event| {
            name.as_ref().is_none_or(|name| {
                let message = property(event, "message").unwrap_or_default();
                *name == text(&property(&message, "transport").unwrap_or_default())
            })
        })
    }
}

/// The message of a stored event.
fn message_value(event: &Value) -> Value {
    let message = property(event, "message").unwrap_or_default();
    Value::new_object(StoredObject::new(message, Kind::Message))
}

impl PhpObject for EventsObject {
    fn class(&self) -> &str {
        NOTIFICATION_EVENTS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["getTransports", "getEvents", "getMessages"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "gettransports" => list(self.transports.iter().cloned().map(Value::from)),
            "getevents" => list(self.of(arguments).map(|event| {
                Value::new_object(EventObject {
                    message: message_value(event),
                    queued: property(event, "queued").is_some_and(|queued| queued.is_truthy()),
                })
            })),
            "getmessages" => list(self.of(arguments).map(message_value)),
            _ => return None,
        }))
    }
}

/// A stored `MessageEvent`.
#[derive(Debug)]
struct EventObject {
    message: Value,
    queued: bool,
}

impl PhpObject for EventObject {
    fn class(&self) -> &str {
        MessageEvent::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["getMessage", "isQueued"].map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getmessage" => self.message.clone(),
            "isqueued" => Value::Bool(self.queued),
            _ => return None,
        }))
    }
}

/// What a [`StoredObject`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A `MessageInterface`: a getter for each stored property.
    Message,
    /// A `Notification`: the same.
    Notification,
    /// A `MessageOptionsInterface`: `toArray()`.
    Options,
}

/// A stored message, notification or message options.
#[derive(Debug)]
struct StoredObject {
    class: String,
    stored: Value,
    kind: Kind,
}

impl StoredObject {
    fn new(stored: Value, kind: Kind) -> Self {
        Self {
            class: class_of(&stored),
            stored,
            kind,
        }
    }
}

impl PhpObject for StoredObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        if self.kind == Kind::Options {
            return vec!["toArray".to_owned()];
        }
        let Some(object) = self.stored.as_object() else {
            return Vec::new();
        };
        object
            .properties()
            .keys()
            .map(|name| {
                let mut method = String::from_utf8_lossy(&name.bytes()).into_owned();
                if let Some(first) = method.get_mut(..1) {
                    first.make_ascii_uppercase();
                }
                method.insert_str(0, "get");
                method
            })
            .collect()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if self.kind == Kind::Options {
            return name
                .eq_ignore_ascii_case("toArray")
                .then(|| Ok(property(&self.stored, "options").unwrap_or_default()));
        }
        let getter = name
            .get(..3)
            .filter(|prefix| prefix.eq_ignore_ascii_case("get"))
            .and_then(|_| name.get(3..))?;
        let value = self
            .stored
            .as_object()?
            .properties()
            .iter()
            .find(|(property, _)| property.bytes().eq_ignore_ascii_case(getter.as_bytes()))
            .map(|(_, value)| value.clone())?;
        let kind = match getter.to_ascii_lowercase().as_str() {
            "notification" => Kind::Notification,
            "options" => Kind::Options,
            _ => return Some(Ok(value)),
        };
        Some(Ok(if value.is_null() {
            Value::Null
        } else {
            Value::new_object(Self::new(value, kind))
        }))
    }
}
