//! Port of Symfony\Component\Messenger\Stamp\DeduplicateStamp.php: the
//! lock key that keeps a message out of a queue while an equal one is
//! queued or being handled (feature `lock`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Stamp/DeduplicateStamp.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use symfony_lock::Key;

use super::{StampInterface, private_properties, stamp_instance_of};
use crate::transport::serialization::classes::{declared, type_error, uninitialized};

/// `string|Key $key`.
#[derive(Debug, Clone)]
pub enum KeyArg {
    /// A resource name: the stamp makes `new Key($key)`.
    Resource(String),
    /// A key, used as is.
    Key(Key),
}

impl From<&str> for KeyArg {
    fn from(resource: &str) -> Self {
        Self::Resource(resource.to_owned())
    }
}

impl From<String> for KeyArg {
    fn from(resource: String) -> Self {
        Self::Resource(resource)
    }
}

impl From<Key> for KeyArg {
    fn from(key: Key) -> Self {
        Self::Key(key)
    }
}

/// `DeduplicateStamp` (final). Clones share the key, as the stamp object
/// does in PHP.
#[derive(Debug, Clone, PartialEq)]
pub struct DeduplicateStamp {
    key: Key,
    ttl: Option<f64>,
    only_deduplicate_in_queue: bool,
}

impl DeduplicateStamp {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Stamp\\DeduplicateStamp";

    /// `new DeduplicateStamp($key)`: a TTL of 300 seconds, and the lock
    /// held until the message is handled.
    pub fn new(key: impl Into<KeyArg>) -> Self {
        Self::with_options(key, Some(300.0), false)
    }

    /// `new DeduplicateStamp($key, $ttl, $onlyDeduplicateInQueue)`.
    pub fn with_options(
        key: impl Into<KeyArg>,
        ttl: Option<f64>,
        only_deduplicate_in_queue: bool,
    ) -> Self {
        let key = match key.into() {
            KeyArg::Resource(resource) => Key::new(resource),
            KeyArg::Key(key) => key,
        };
        Self {
            key,
            ttl,
            only_deduplicate_in_queue,
        }
    }

    /// `onlyDeduplicateInQueue()`.
    pub const fn only_deduplicate_in_queue(&self) -> bool {
        self.only_deduplicate_in_queue
    }

    /// `getKey()`.
    pub const fn get_key(&self) -> &Key {
        &self.key
    }

    /// `getTtl()`.
    pub const fn get_ttl(&self) -> Option<f64> {
        self.ttl
    }

    /// The stamp `unserialize()` rebuilds: `Key $key`, `?float $ttl`,
    /// `bool $onlyDeduplicateInQueue`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError`, or an `Error` when the data did not set a
    /// property.
    pub fn from_properties(properties: &PhpArray) -> Result<Self, Thrown> {
        let (mut key, mut ttl, mut only) = (None, None, None);
        for (name, value) in declared(properties, Self::CLASS) {
            match name.as_str() {
                "key" => {
                    key = Some(Key::from_value(&value).ok_or_else(|| {
                        type_error(Self::CLASS, "key", symfony_lock::key::CLASS, &value)
                    })?);
                }
                "ttl" => {
                    ttl = Some(match value {
                        Value::Null => None,
                        Value::Float(ttl) => Some(ttl),
                        #[expect(clippy::cast_precision_loss, reason = "PHP's int to float")]
                        Value::Int(ttl) => Some(ttl as f64),
                        other => return Err(type_error(Self::CLASS, "ttl", "?float", &other)),
                    });
                }
                "onlyDeduplicateInQueue" => {
                    only = Some(match value {
                        Value::Bool(only) => only,
                        other => {
                            return Err(type_error(
                                Self::CLASS,
                                "onlyDeduplicateInQueue",
                                "bool",
                                &other,
                            ));
                        }
                    });
                }
                _ => {}
            }
        }
        Ok(Self {
            key: key.ok_or_else(|| uninitialized(Self::CLASS, "key"))?,
            ttl: ttl.ok_or_else(|| uninitialized(Self::CLASS, "ttl"))?,
            only_deduplicate_in_queue: only
                .ok_or_else(|| uninitialized(Self::CLASS, "onlyDeduplicateInQueue"))?,
        })
    }
}

impl PhpObject for DeduplicateStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn methods(&self) -> Vec<String> {
        crate::stamp::getter_names(self)
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        crate::stamp::call_getter(self, name)
    }

    fn properties(&self) -> PhpArray {
        private_properties(
            Self::CLASS,
            vec![
                ("key", self.key.to_value()),
                ("ttl", self.ttl.map_or(Value::Null, Value::Float)),
                (
                    "onlyDeduplicateInQueue",
                    Value::Bool(self.only_deduplicate_in_queue),
                ),
            ],
        )
    }

    fn instance_of(&self, class: &str) -> bool {
        stamp_instance_of(class, false)
    }
}

impl StampInterface for DeduplicateStamp {}
