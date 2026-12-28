//! Port of Symfony\Component\Messenger\Bridge\Beanstalkd\Transport\BeanstalkdPriorityStamp.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/beanstalkd-messenger Transport/BeanstalkdPriorityStamp.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_messenger::stamp::{STAMP_INTERFACE, StampInterface};

/// The priority a message is put in the tube with; the receiver adds the
/// one it was reserved with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeanstalkdPriorityStamp {
    pub priority: i64,
}

impl BeanstalkdPriorityStamp {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Beanstalkd\\Transport\\BeanstalkdPriorityStamp";

    /// `new BeanstalkdPriorityStamp($priority)`.
    #[must_use]
    pub const fn new(priority: i64) -> Self {
        Self { priority }
    }
}

impl PhpObject for BeanstalkdPriorityStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("priority", Value::Int(self.priority));
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        class == Self::CLASS || class == STAMP_INTERFACE
    }
}

impl StampInterface for BeanstalkdPriorityStamp {}
