//! Port of Symfony\Component\Messenger\Bridge\Beanstalkd\Transport\BeanstalkdReceivedStamp.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/beanstalkd-messenger Transport/BeanstalkdReceivedStamp.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_messenger::stamp::{NON_SENDABLE_STAMP_INTERFACE, STAMP_INTERFACE, StampInterface};

/// The id and tube of a message the receiver reserved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeanstalkdReceivedStamp {
    id: String,
    tube: String,
}

impl BeanstalkdReceivedStamp {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Beanstalkd\\Transport\\BeanstalkdReceivedStamp";

    /// `new BeanstalkdReceivedStamp($id, $tube)`.
    pub fn new(id: impl Into<String>, tube: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            tube: tube.into(),
        }
    }

    /// `getId()`.
    #[must_use]
    pub fn get_id(&self) -> &str {
        &self.id
    }

    /// `getTube()`.
    #[must_use]
    pub fn get_tube(&self) -> &str {
        &self.tube
    }
}

impl PhpObject for BeanstalkdReceivedStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            format!("\0{}\0id", Self::CLASS),
            Value::from(self.id.as_str()),
        );
        properties.insert(
            format!("\0{}\0tube", Self::CLASS),
            Value::from(self.tube.as_str()),
        );
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        class == Self::CLASS || class == STAMP_INTERFACE || class == NON_SENDABLE_STAMP_INTERFACE
    }
}

impl StampInterface for BeanstalkdReceivedStamp {}
