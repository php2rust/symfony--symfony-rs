//! Port of Message/RedispatchMessage.php: a message to dispatch again, to
//! the transports it names.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Message/RedispatchMessage.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::envelope::Envelope;
use crate::transport::serialization::classes::{declared, type_error, uninitialized};

/// `array|string $transportNames`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportNames {
    /// One name, as a string.
    Name(String),
    /// A list of names.
    List(Vec<String>),
}

impl TransportNames {
    /// `(array) $transportNames`.
    pub fn names(&self) -> Vec<String> {
        match self {
            Self::Name(name) => vec![name.clone()],
            Self::List(names) => names.clone(),
        }
    }

    /// The names without the empty ones; none means "the senders that are
    /// configured for the message".
    pub fn not_empty(&self) -> Vec<String> {
        let mut names = self.names();
        names.retain(|name| !name.is_empty());
        names
    }

    fn value(&self) -> Value {
        match self {
            Self::Name(name) => Value::from(name.as_str()),
            Self::List(names) => {
                let mut list = PhpArray::new();
                for name in names {
                    list.push(Value::from(name.as_str())).ok();
                }
                Value::Array(list)
            }
        }
    }
}

/// `RedispatchMessage` (final, `\Stringable`).
#[derive(Debug, Clone)]
pub struct RedispatchMessage {
    /// The message, or the message already wrapped in an [`Envelope`].
    pub envelope: Object,
    /// The transports to use.
    pub transport_names: TransportNames,
}

impl RedispatchMessage {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Message\\RedispatchMessage";

    /// `new RedispatchMessage($envelope, $transportNames)`.
    pub const fn new(envelope: Object, transport_names: TransportNames) -> Self {
        Self {
            envelope,
            transport_names,
        }
    }

    /// What `unserialize()` makes of `properties`.
    pub(crate) fn from_properties(properties: &PhpArray) -> Result<Self, Thrown> {
        let (mut envelope, mut transport_names) = (None, None);
        for (name, value) in declared(properties, Self::CLASS) {
            match (name.as_str(), value) {
                ("envelope", Value::Object(object)) => envelope = Some(object),
                ("envelope", other) => {
                    return Err(type_error(Self::CLASS, &name, "object", &other));
                }
                ("transportNames", Value::Array(names)) => {
                    transport_names = Some(TransportNames::List(
                        names
                            .values()
                            .filter_map(Value::to_php_string)
                            .map(|name| name.to_string_lossy().into_owned())
                            .collect(),
                    ));
                }
                ("transportNames", Value::String(name)) => {
                    transport_names =
                        Some(TransportNames::Name(name.to_string_lossy().into_owned()));
                }
                ("transportNames", other) => {
                    return Err(type_error(Self::CLASS, &name, "array|string", &other));
                }
                _ => {}
            }
        }
        Ok(Self {
            envelope: envelope.ok_or_else(|| uninitialized(Self::CLASS, "envelope"))?,
            transport_names: transport_names
                .ok_or_else(|| uninitialized(Self::CLASS, "transportNames"))?,
        })
    }

    /// The message as an [`Object`].
    pub fn into_object(self) -> Object {
        Arc::new(self)
    }

    /// `$message instanceof RedispatchMessage`, as one.
    pub fn of(message: &Object) -> Option<&Self> {
        message.downcast_ref::<Self>()
    }
}

impl PhpObject for RedispatchMessage {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("envelope", Value::Object(Arc::clone(&self.envelope)));
        properties.insert("transportNames", self.transport_names.value());
        properties
    }

    fn to_php_string(&self) -> Option<PhpString> {
        let message = self
            .envelope
            .downcast_ref::<Envelope>()
            .map_or(&self.envelope, Envelope::get_message);
        let message = message.to_php_string().map_or_else(
            || message.class().to_owned(),
            |text| text.to_string_lossy().into_owned(),
        );
        let names = self.transport_names.not_empty();
        Some(PhpString::from(if names.is_empty() {
            message
        } else {
            format!("{message} via {}", names.join(", "))
        }))
    }

    fn is_stringable(&self) -> bool {
        true
    }
}
