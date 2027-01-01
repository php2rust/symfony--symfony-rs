//! The stamps that hold other messages: the next steps of a chain, the
//! message to dispatch on failure, and the message that failed.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Stamp/ChainStamp.php Stamp/DispatchOnFailureStamp.php Stamp/FailedMessageStamp.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};

use super::simple::assign;
use super::{
    NON_SENDABLE_STAMP_INTERFACE, StampInterface, private_properties, stamp, stamp_instance_of,
};
use crate::Envelope;
use crate::exception::{ExceptionClass, MessengerException, Result};
use crate::transport::serialization::classes::{declared, type_error, uninitialized};

/// The message without the stamps that senders drop: it travels inside
/// another envelope, which does not strip these stamps for it.
fn sendable(message: Object) -> Object {
    match message.downcast_ref::<Envelope>() {
        Some(envelope) => envelope
            .without_stamps_of_type(NON_SENDABLE_STAMP_INTERFACE)
            .into_object(),
        None => message,
    }
}

/// An object from an unserialized value (`object` property).
fn object(class: &str, property: &str, value: &Value) -> std::result::Result<Object, Thrown> {
    match value {
        Value::Object(object) => Ok(Arc::clone(object)),
        other => Err(type_error(class, property, "object", other)),
    }
}

/// `ChainStamp` (final): the messages to dispatch one after another once
/// the current message is handled.
#[derive(Debug, Clone)]
pub struct ChainStamp {
    messages: Vec<Object>,
}

impl ChainStamp {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Stamp\\ChainStamp";

    /// `new ChainStamp(...$messages)`: messages, or messages in envelopes,
    /// in handling order.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` without messages.
    pub fn new(messages: impl IntoIterator<Item = Object>) -> Result<Self> {
        let messages: Vec<Object> = messages.into_iter().map(sendable).collect();
        if messages.is_empty() {
            return Err(MessengerException::new(
                ExceptionClass::InvalidArgument,
                "A chain needs at least one message.",
            )
            .into());
        }
        Ok(Self { messages })
    }

    /// `ChainStamp::envelope($first, ...$next)`: the envelope of the first
    /// message with a `ChainStamp` of the next ones.
    pub fn envelope(first: Object, next: impl IntoIterator<Item = Object>) -> Envelope {
        let stamps = Self::new(next).map(stamp).into_iter().collect();
        Envelope::wrap(first, stamps)
    }

    /// `getMessages()`: each one a message or an envelope.
    pub fn get_messages(&self) -> &[Object] {
        &self.messages
    }

    /// The stamp `unserialize()` rebuilds from its properties.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` for a property of another type.
    pub fn from_properties(properties: &PhpArray) -> std::result::Result<Self, Thrown> {
        let mut messages = Vec::new();
        for (name, value) in declared(properties, Self::CLASS) {
            if name == "messages" {
                let list: PhpArray = assign(Self::CLASS, "messages", &value)?;
                messages = list
                    .values()
                    .map(|message| object(Self::CLASS, "messages", message))
                    .collect::<std::result::Result<_, _>>()?;
            }
        }
        Ok(Self { messages })
    }
}

impl PhpObject for ChainStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn methods(&self) -> Vec<String> {
        crate::stamp::getter_names(self)
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<std::result::Result<Value, Thrown>> {
        crate::stamp::call_getter(self, name)
    }

    fn properties(&self) -> PhpArray {
        private_properties(
            Self::CLASS,
            vec![(
                "messages",
                Value::Array(PhpArray::list(
                    self.messages
                        .iter()
                        .map(|message| Value::Object(Arc::clone(message))),
                )),
            )],
        )
    }

    fn instance_of(&self, class: &str) -> bool {
        stamp_instance_of(class, false)
    }
}

impl StampInterface for ChainStamp {}

/// A stamp with one `$message` property.
macro_rules! message_stamp {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone)]
        pub struct $name {
            message: Object,
        }

        impl $name {
            pub const CLASS: &'static str =
                concat!("Symfony\\Component\\Messenger\\Stamp\\", stringify!($name));

            /// `getMessage()`.
            pub const fn get_message(&self) -> &Object {
                &self.message
            }

            /// The stamp `unserialize()` rebuilds from its properties.
            ///
            /// # Errors
            ///
            /// PHP's `TypeError` for a property of another type, and an
            /// `Error` for one the data did not set.
            pub fn from_properties(
                properties: &PhpArray,
            ) -> std::result::Result<Self, Thrown> {
                let mut message = None;
                for (name, value) in declared(properties, Self::CLASS) {
                    if name == "message" {
                        message = Some(object(Self::CLASS, "message", &value)?);
                    }
                }
                Ok(Self {
                    message: message.ok_or_else(|| uninitialized(Self::CLASS, "message"))?,
                })
            }
        }

        impl PhpObject for $name {
            fn class(&self) -> &str {
                Self::CLASS
            }

            fn methods(&self) -> Vec<String> {
                crate::stamp::getter_names(self)
            }

            fn call_method(&self, name: &str, _: &[Value]) -> Option<std::result::Result<Value, Thrown>> {
                crate::stamp::call_getter(self, name)
            }

            fn properties(&self) -> PhpArray {
                private_properties(
                    Self::CLASS,
                    vec![("message", Value::Object(Arc::clone(&self.message)))],
                )
            }

            fn instance_of(&self, class: &str) -> bool {
                stamp_instance_of(class, false)
            }
        }

        impl StampInterface for $name {}
    };
}

message_stamp! {
    /// `DispatchOnFailureStamp` (final): the message to dispatch when the
    /// current message fails for good. It takes the place of the failure
    /// transport.
    DispatchOnFailureStamp
}

impl DispatchOnFailureStamp {
    /// `new DispatchOnFailureStamp($message)`: a message, or a message in
    /// an envelope.
    pub fn new(message: Object) -> Self {
        Self {
            message: sendable(message),
        }
    }
}

message_stamp! {
    /// `FailedMessageStamp` (final): the message whose failure caused the
    /// current message to be dispatched.
    FailedMessageStamp
}

impl FailedMessageStamp {
    /// `new FailedMessageStamp($message)`: the message that failed, or its
    /// envelope, of which only the message is kept.
    pub fn new(message: Object) -> Self {
        let message = message
            .downcast_ref::<Envelope>()
            .map(|envelope| Arc::clone(envelope.get_message()))
            .unwrap_or(message);
        Self { message }
    }
}
