//! Port of Symfony\Component\Messenger\Bridge\Beanstalkd\Transport\BeanstalkdTubeStamp.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! An outbox keeps the stamp; PHP's autoloader finds its class when an
//! `OutboxSender` restores it. Here the sender and the transport declare it
//! to the messenger serializers with [`register_classes`].
//!
//! Upstream: symfony/beanstalkd-messenger Transport/BeanstalkdTubeStamp.php

use std::sync::Once;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use symfony_messenger::stamp::{
    NON_SENDABLE_STAMP_INTERFACE, SENDER_STAMP_INTERFACE, STAMP_INTERFACE, StampInterface,
};
use symfony_messenger::transport::serialization::classes::{
    declared, register_stamp, type_error, uninitialized,
};

/// The tube to put a message in instead of the one of the transport.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeanstalkdTubeStamp {
    pub tube: String,
}

impl BeanstalkdTubeStamp {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Beanstalkd\\Transport\\BeanstalkdTubeStamp";

    /// `new BeanstalkdTubeStamp($tube)`.
    #[must_use]
    pub fn new(tube: impl Into<String>) -> Self {
        Self { tube: tube.into() }
    }

    /// What `unserialize()` makes of the properties.
    fn from_properties(properties: &PhpArray) -> Result<Self, Thrown> {
        let tube = declared(properties, Self::CLASS)
            .into_iter()
            .find_map(|(property, value)| (property == "tube").then_some(value))
            .ok_or_else(|| uninitialized(Self::CLASS, "tube"))?;
        match tube {
            Value::String(tube) => Ok(Self::new(tube.to_string_lossy())),
            value => Err(type_error(Self::CLASS, "tube", "string", &value)),
        }
    }
}

/// Declares the stamp that an outbox keeps.
pub fn register_classes() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        register_stamp(
            BeanstalkdTubeStamp::CLASS,
            BeanstalkdTubeStamp::from_properties,
        );
    });
}

impl PhpObject for BeanstalkdTubeStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("tube", Value::from(self.tube.as_str()));
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        class == Self::CLASS
            || class == STAMP_INTERFACE
            || class == NON_SENDABLE_STAMP_INTERFACE
            || class == SENDER_STAMP_INTERFACE
    }
}

impl StampInterface for BeanstalkdTubeStamp {}
