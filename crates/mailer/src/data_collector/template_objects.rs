//! The objects the profiler's mailer panel
//! (`@WebProfiler/Collector/mailer.html.twig`) reads from
//! `MessageDataCollector::getEvents()`: the `MessageEvents`, each
//! `MessageEvent`, its envelope and addresses, and the messages with
//! their headers, parts and attachments, with the PHP methods the panel
//! calls.
//!
//! They are made from the collector's stored data (the profile's form):
//! each message is read back from its `__serialize()` data, as PHP's
//! `unserialize()` of a stored profile does. A message whose attached
//! file was deleted since then fails where PHP fails: when its body is
//! read.
//!
//! Upstream: none

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_mime::header::{Header, Headers};
use symfony_mime::part::{Body, DataPart, Part};
use symfony_mime::serialization::{serialize_payload, unserialize_message};
use symfony_mime::{Address, AnyMessage};

use crate::event::{MessageEvent, MessageEvents};

/// What a PHP method call gives.
type MethodResult = Option<Result<Value, Thrown>>;

/// A mime exception as PHP sees it.
fn thrown(error: &symfony_mime::Error) -> Thrown {
    Thrown::new(error.class_name(), PhpString::from(error.message()), 0)
}

fn bytes(result: symfony_mime::Result<Vec<u8>>) -> Result<Value, Thrown> {
    result
        .map(|b| Value::String(PhpString::from(b)))
        .map_err(|e| thrown(&e))
}

/// `$object->$name` of a stored object.
fn property(value: &Value, name: &str) -> Value {
    value
        .as_object()
        .and_then(|object| object.properties().get(&Key::from(name)).cloned())
        .unwrap_or_default()
}

fn list(values: impl IntoIterator<Item = Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// The `MessageEvents` of the collector's stored data (`events`).
pub fn events_value(stored: &Value) -> Value {
    let events = match property(stored, "events") {
        Value::Array(events) => events.values().map(event_value).collect(),
        _ => Vec::new(),
    };
    let transports = match property(stored, "transports") {
        Value::Array(transports) => transports
            .keys()
            .map(|k| String::from_utf8_lossy(&k.bytes()).into_owned())
            .collect(),
        _ => Vec::new(),
    };
    Value::new_object(EventsObject { events, transports })
}

/// `MessageEvents`.
#[derive(Debug)]
struct EventsObject {
    events: Vec<EventObject>,
    transports: Vec<String>,
}

impl EventsObject {
    /// The events of transport `name` (all for null).
    fn of(&self, arguments: &[Value]) -> impl Iterator<Item = &EventObject> {
        let name = arguments.first().filter(|n| !n.is_null()).map(text);
        self.events
            .iter()
            .filter(move |event| name.as_ref().is_none_or(|n| *n == event.transport))
    }
}

impl PhpObject for EventsObject {
    fn class(&self) -> &str {
        MessageEvents::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["getTransports", "getEvents", "getMessages"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> MethodResult {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "gettransports" => list(self.transports.iter().map(|t| Value::from(t.as_str()))),
            "getevents" => list(self.of(arguments).map(|e| Value::new_object(e.clone()))),
            "getmessages" => list(self.of(arguments).map(|e| e.message.clone())),
            _ => return None,
        }))
    }
}

/// A stored `MessageEvent`.
fn event_value(stored: &Value) -> EventObject {
    let message = property(stored, "message");
    let message = match message.as_object() {
        Some(object) => {
            let payload = serialize_payload(object.class(), &object.properties());
            match unserialize_message(&payload) {
                Ok(Some(message)) => MessageObject::value(message),
                _ => message.clone(),
            }
        }
        None => message,
    };
    let envelope = property(stored, "envelope");
    let recipients = match property(&envelope, "recipients") {
        Value::Array(recipients) => recipients.values().map(address_value).collect(),
        _ => Vec::new(),
    };
    let sender = property(&envelope, "sender");
    EventObject {
        message,
        envelope: Value::new_object(EnvelopeObject {
            class: envelope
                .as_object()
                .map_or_default(|o| o.class().to_owned()),
            sender: (!sender.is_null()).then(|| address_value(&sender)),
            recipients,
        }),
        transport: text(&property(stored, "transport")),
        queued: property(stored, "queued").is_truthy(),
        rejected: property(stored, "rejected").is_truthy(),
    }
}

/// `MessageEvent`.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the event's two flags, isQueued() and isRejected()"
)]
struct EventObject {
    message: Value,
    envelope: Value,
    transport: String,
    queued: bool,
    rejected: bool,
}

impl PhpObject for EventObject {
    fn class(&self) -> &str {
        MessageEvent::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        [
            "getMessage",
            "getEnvelope",
            "getTransport",
            "isQueued",
            "isRejected",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> MethodResult {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getmessage" => self.message.clone(),
            "getenvelope" => self.envelope.clone(),
            "gettransport" => Value::from(self.transport.as_str()),
            "isqueued" => Value::Bool(self.queued),
            "isrejected" => Value::Bool(self.rejected),
            _ => return None,
        }))
    }
}

/// `Envelope`.
#[derive(Debug)]
struct EnvelopeObject {
    class: String,
    sender: Option<Value>,
    recipients: Vec<Value>,
}

impl PhpObject for EnvelopeObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["getSender", "getRecipients"].map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> MethodResult {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getsender" => self.sender.clone().unwrap_or_default(),
            "getrecipients" => list(self.recipients.iter().cloned()),
            _ => return None,
        }))
    }
}

/// A stored `Address` as an object with `toString()`.
fn address_value(stored: &Value) -> Value {
    let address = Address::new(
        text(&property(stored, "address")),
        text(&property(stored, "name")),
    );
    match address {
        Ok(address) => Value::new_object(AddressObject(address)),
        Err(_) => stored.clone(),
    }
}

/// `Address`.
#[derive(Debug)]
struct AddressObject(Address);

impl PhpObject for AddressObject {
    fn class(&self) -> &str {
        symfony_mime::address::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["getAddress", "getName", "toString"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> MethodResult {
        Some(match name.to_ascii_lowercase().as_str() {
            "getaddress" => Ok(Value::String(PhpString::from(self.0.get_address()))),
            "getname" => Ok(Value::String(PhpString::from(self.0.get_name()))),
            "tostring" => bytes(self.0.to_string()),
            _ => return None,
        })
    }
}

/// A message: `RawMessage`, `Message` or `Email`.
#[derive(Debug)]
struct MessageObject {
    class: &'static str,
    message: Arc<Mutex<AnyMessage>>,
}

impl MessageObject {
    fn value(message: AnyMessage) -> Value {
        let class = match &message {
            AnyMessage::Raw(_) => "Symfony\\Component\\Mime\\RawMessage",
            AnyMessage::Message(_) => "Symfony\\Component\\Mime\\Message",
            AnyMessage::Email(email) => email.class(),
        };
        Value::new_object(Self {
            class,
            message: Arc::new(Mutex::new(message)),
        })
    }
}

/// A text body as `getTextBody()`/`getHtmlBody()` give it: a string; a
/// stream or a file is not a string here (PHP gives a resource), so null.
fn body_value(body: Option<&Body>) -> Value {
    match body {
        Some(Body::String(body)) => Value::String(PhpString::from(body.clone())),
        _ => Value::Null,
    }
}

impl PhpObject for MessageObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        let message = self.message.lock().unwrap_or_else(PoisonError::into_inner);
        let mut methods = vec!["toString"];
        match &*message {
            AnyMessage::Raw(_) => {}
            AnyMessage::Message(_) => methods.extend(["getHeaders", "getBody"]),
            AnyMessage::Email(_) => methods.extend([
                "getHeaders",
                "getBody",
                "getAttachments",
                "getTextBody",
                "getTextCharset",
                "getHtmlBody",
                "getHtmlCharset",
            ]),
        }
        methods.into_iter().map(str::to_owned).collect()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> MethodResult {
        let message = self.message.lock().unwrap_or_else(PoisonError::into_inner);
        let name = name.to_ascii_lowercase();
        if name == "tostring" {
            return Some(bytes(message.to_string()));
        }
        Some(match (&*message, name.as_str()) {
            (AnyMessage::Message(m), "getheaders") => Ok(headers_value(m.get_headers())),
            (AnyMessage::Email(e), "getheaders") => Ok(headers_value(e.get_headers())),
            (AnyMessage::Message(m), "getbody") => {
                Ok(m.get_body().cloned().map_or(Value::Null, part_value))
            }
            (AnyMessage::Email(e), "getbody") => {
                e.get_body().map(part_value).map_err(|e| thrown(&e))
            }
            (AnyMessage::Email(e), "getattachments") => Ok(list(
                e.get_attachments()
                    .into_iter()
                    .map(|part| part_value(Part::Data(part))),
            )),
            (AnyMessage::Email(e), "gettextbody") => Ok(body_value(e.get_text_body())),
            (AnyMessage::Email(e), "gethtmlbody") => Ok(body_value(e.get_html_body())),
            (AnyMessage::Email(e), "gettextcharset") => {
                Ok(e.get_text_charset().map_or(Value::Null, Value::from))
            }
            (AnyMessage::Email(e), "gethtmlcharset") => {
                Ok(e.get_html_charset().map_or(Value::Null, Value::from))
            }
            _ => return None,
        })
    }
}

fn headers_value(headers: &Headers) -> Value {
    Value::new_object(HeadersObject(headers.clone()))
}

/// `Headers`.
#[derive(Debug)]
struct HeadersObject(Headers);

impl PhpObject for HeadersObject {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Mime\\Header\\Headers"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["get", "has", "all", "toString"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> MethodResult {
        let header_name = || arguments.first().map_or_else(String::new, text);
        Some(match name.to_ascii_lowercase().as_str() {
            "get" => Ok(self
                .0
                .get(&header_name())
                .map_or(Value::Null, |h| header_value(h.clone()))),
            "has" => Ok(Value::Bool(self.0.get(&header_name()).is_some())),
            "all" => Ok(list(
                self.0.all().map(|(_, header)| header_value(header.clone())),
            )),
            "tostring" => bytes(self.0.to_string()),
            _ => return None,
        })
    }
}

fn header_value(header: Header) -> Value {
    Value::new_object(HeaderObject(header))
}

/// A header.
#[derive(Debug)]
struct HeaderObject(Header);

impl PhpObject for HeaderObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["getName", "getBodyAsString", "toString"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> MethodResult {
        Some(match name.to_ascii_lowercase().as_str() {
            "getname" => Ok(Value::from(self.0.get_name())),
            "getbodyasstring" => bytes(self.0.get_body_as_string()),
            "tostring" => bytes(self.0.to_string()),
            _ => return None,
        })
    }
}

fn part_value(part: Part) -> Value {
    Value::new_object(PartObject(part))
}

/// A part (`AbstractPart`).
#[derive(Debug)]
struct PartObject(Part);

impl PartObject {
    fn data(&self) -> Option<&DataPart> {
        match &self.0 {
            Part::Data(part) => Some(part),
            _ => None,
        }
    }
}

impl PhpObject for PartObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        let mut methods = vec![
            "getHeaders",
            "getMediaType",
            "getMediaSubtype",
            "bodyToString",
            "toString",
            "asDebugString",
        ];
        match &self.0 {
            Part::Data(_) => methods.extend(["getBody", "getFilename", "getContentType"]),
            Part::Text(_) => methods.push("getBody"),
            _ => {}
        }
        methods.into_iter().map(str::to_owned).collect()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> MethodResult {
        let name = name.to_ascii_lowercase();
        Some(match name.as_str() {
            "getheaders" => Ok(headers_value(self.0.get_headers())),
            "getmediatype" => Ok(Value::from(self.0.get_media_type())),
            "getmediasubtype" => Ok(Value::from(self.0.get_media_subtype())),
            "bodytostring" => bytes(self.0.body_to_string()),
            "tostring" => bytes(self.0.to_string()),
            "asdebugstring" => self
                .0
                .as_debug_string()
                .map(|s| Value::from(s.as_str()))
                .map_err(|e| thrown(&e)),
            "getbody" => match &self.0 {
                Part::Data(part) => bytes(part.get_body()),
                Part::Text(part) => bytes(part.get_body()),
                _ => return None,
            },
            "getfilename" => Ok(self
                .data()?
                .get_filename()
                .map_or(Value::Null, |f| Value::String(PhpString::from(f)))),
            "getcontenttype" => Ok(Value::from(self.data()?.get_content_type().as_str())),
            _ => return None,
        })
    }
}
