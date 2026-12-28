//! Port of Symfony\Component\Messenger\Bridge\Amqp\Transport\AmqpStamp.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! An outbox keeps the stamp; PHP's autoloader finds its class when an
//! `OutboxSender` restores it. Here the sender and the transport declare it
//! to the messenger serializers with [`register_classes`].
//!
//! Upstream: symfony/amqp-messenger Transport/AmqpStamp.php

use std::sync::Once;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_messenger::stamp::{
    NON_SENDABLE_STAMP_INTERFACE, SENDER_STAMP_INTERFACE, STAMP_INTERFACE, StampInterface,
};
use symfony_messenger::transport::serialization::classes::{
    declared, register_stamp, type_error, uninitialized,
};

use crate::ext_amqp::{AMQP_NOPARAM, AmqpEnvelope};

/// The routing key, flags and attributes to publish a message with.
#[derive(Debug, Clone, PartialEq)]
pub struct AmqpStamp {
    routing_key: Option<String>,
    flags: i64,
    attributes: PhpArray,
    is_retry_attempt: bool,
}

impl Default for AmqpStamp {
    fn default() -> Self {
        Self::new(None, AMQP_NOPARAM, PhpArray::new())
    }
}

fn optional(value: Option<&str>) -> Value {
    value.map_or(Value::Null, Value::from)
}

impl AmqpStamp {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Amqp\\Transport\\AmqpStamp";

    /// `new AmqpStamp($routingKey, $flags, $attributes)`.
    #[must_use]
    pub const fn new(routing_key: Option<String>, flags: i64, attributes: PhpArray) -> Self {
        Self {
            routing_key,
            flags,
            attributes,
            is_retry_attempt: false,
        }
    }

    /// What `unserialize()` makes of the properties.
    fn from_properties(properties: &PhpArray) -> Result<Self, Thrown> {
        let mut stamp = Self::default();
        let mut set = [false; 3];
        for (property, value) in declared(properties, Self::CLASS) {
            let refuse = |declared_type| type_error(Self::CLASS, &property, declared_type, &value);
            match property.as_str() {
                "isRetryAttempt" => {
                    let Value::Bool(is_retry_attempt) = value else {
                        return Err(refuse("bool"));
                    };
                    stamp.is_retry_attempt = is_retry_attempt;
                }
                "routingKey" => {
                    stamp.routing_key = match &value {
                        Value::Null => None,
                        Value::String(key) => Some(key.to_string_lossy().into_owned()),
                        _ => return Err(refuse("?string")),
                    };
                    set[0] = true;
                }
                "flags" => {
                    let Value::Int(flags) = value else {
                        return Err(refuse("int"));
                    };
                    stamp.flags = flags;
                    set[1] = true;
                }
                "attributes" => {
                    let Value::Array(attributes) = value else {
                        return Err(refuse("array"));
                    };
                    stamp.attributes = attributes;
                    set[2] = true;
                }
                _ => {}
            }
        }
        for (set, property) in set.into_iter().zip(["routingKey", "flags", "attributes"]) {
            if !set {
                return Err(uninitialized(Self::CLASS, property));
            }
        }
        Ok(stamp)
    }

    /// `getRoutingKey()`.
    #[must_use]
    pub fn get_routing_key(&self) -> Option<&str> {
        self.routing_key.as_deref()
    }

    /// `getFlags()`.
    #[must_use]
    pub const fn get_flags(&self) -> i64 {
        self.flags
    }

    /// `getAttributes()`.
    #[must_use]
    pub const fn get_attributes(&self) -> &PhpArray {
        &self.attributes
    }

    /// `isRetryAttempt()`.
    #[must_use]
    pub const fn is_retry_attempt(&self) -> bool {
        self.is_retry_attempt
    }

    /// `AmqpStamp::createFromAmqpEnvelope($amqpEnvelope, $previousStamp, $retryRoutingKey)`.
    #[must_use]
    pub fn create_from_amqp_envelope(
        amqp_envelope: &AmqpEnvelope,
        previous_stamp: Option<&Self>,
        retry_routing_key: Option<&str>,
    ) -> Self {
        let mut attr = previous_stamp.map_or_default(|s| s.attributes.clone());
        let set_default = |attr: &mut PhpArray, key: &str, value: Value| {
            if crate::php::get(attr, key).is_none() {
                attr.insert(key, value);
            }
        };
        // the broker also routes a message to the routing keys of its CC header, and keeps that header when delivering it
        // stamps are encoded again by the serializer: copying them would bring back the ones removed from the envelope
        let mut headers = PhpArray::new();
        for (name, value) in amqp_envelope.get_headers().iter() {
            if *name == Key::from("CC") {
                continue;
            }
            if let Key::Str(s) = name
                && s.as_bytes().starts_with(b"X-Message-Stamp-")
            {
                continue;
            }
            headers.insert(name.clone(), value.clone());
        }
        set_default(&mut attr, "headers", Value::Array(headers));
        set_default(
            &mut attr,
            "content_type",
            optional(amqp_envelope.get_content_type()),
        );
        set_default(
            &mut attr,
            "content_encoding",
            optional(amqp_envelope.get_content_encoding()),
        );
        set_default(
            &mut attr,
            "delivery_mode",
            Value::Int(amqp_envelope.get_delivery_mode()),
        );
        if crate::php::get(&attr, "priority").is_none() {
            let priority = amqp_envelope.get_priority();
            // ext-amqp returns 0 when the priority property is not set, making it indistinguishable from explicit 0.
            if priority != 0 {
                attr.insert("priority", Value::Int(priority));
            }
        }
        set_default(
            &mut attr,
            "timestamp",
            amqp_envelope
                .get_timestamp()
                .map_or(Value::Null, Value::Int),
        );
        set_default(&mut attr, "app_id", optional(amqp_envelope.get_app_id()));
        set_default(
            &mut attr,
            "message_id",
            optional(amqp_envelope.get_message_id()),
        );
        // user_id is not copied: the broker rejects a user_id that is not the user of the connection that publishes the message
        set_default(
            &mut attr,
            "expiration",
            optional(amqp_envelope.get_expiration()),
        );
        set_default(&mut attr, "type", optional(amqp_envelope.get_type()));
        set_default(
            &mut attr,
            "reply_to",
            optional(amqp_envelope.get_reply_to()),
        );
        set_default(
            &mut attr,
            "correlation_id",
            optional(amqp_envelope.get_correlation_id()),
        );

        let flags = previous_stamp.map_or(AMQP_NOPARAM, |s| s.flags);
        match retry_routing_key {
            None => Self::new(
                previous_stamp
                    .and_then(|s| s.routing_key.clone())
                    .or_else(|| Some(amqp_envelope.get_routing_key().to_owned())),
                flags,
                attr,
            ),
            Some(key) => {
                let mut stamp = Self::new(Some(key.to_owned()), flags, attr);
                stamp.is_retry_attempt = true;
                stamp
            }
        }
    }

    /// `AmqpStamp::createWithAttributes($attributes, $previousStamp)`.
    #[must_use]
    pub fn create_with_attributes(attributes: &PhpArray, previous_stamp: Option<&Self>) -> Self {
        Self::new(
            previous_stamp.and_then(|s| s.routing_key.clone()),
            previous_stamp.map_or(AMQP_NOPARAM, |s| s.flags),
            crate::php::array_merge(
                &previous_stamp.map_or_default(|s| s.attributes.clone()),
                attributes,
            ),
        )
    }
}

/// Declares the stamp that an outbox keeps.
pub fn register_classes() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| register_stamp(AmqpStamp::CLASS, AmqpStamp::from_properties));
}

impl PhpObject for AmqpStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let prefix = |name: &str| format!("\0{}\0{name}", Self::CLASS);
        let mut properties = PhpArray::new();
        properties.insert(prefix("isRetryAttempt"), Value::Bool(self.is_retry_attempt));
        properties.insert(prefix("routingKey"), optional(self.routing_key.as_deref()));
        properties.insert(prefix("flags"), Value::Int(self.flags));
        properties.insert(prefix("attributes"), Value::Array(self.attributes.clone()));
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        class == Self::CLASS
            || class == STAMP_INTERFACE
            || class == NON_SENDABLE_STAMP_INTERFACE
            || class == SENDER_STAMP_INTERFACE
    }
}

impl StampInterface for AmqpStamp {}
